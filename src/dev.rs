//! For this repository's examples and scripts. Not part of the API.

pub use crate::scopes::dump as dump_scopes;
pub use crate::source::Source;
pub use crate::tree::{Ast, ParseError, RubyVersion, dump};
pub use crate::versions::gems;

use crate::cli::lint::{File, Native};
use crate::config::{
    Config, ConfigError, ConfigStore, CopInfo, CopSet, Env, FindOptions, LoadOptions, PluginConfig,
    Registry, Selection, Value, find_files,
};
use crate::cop::{Cop, CopDef};
use crate::directive::Directives;
use crate::engine::{ActiveCop, Plan, Plans, Report, Scanner, in_parallel};
use std::collections::HashMap;
use std::ops::ControlFlow;
use std::path::Path;
use std::sync::Arc;

/// Parses without building a tree, to measure the parse alone.
pub fn parse_only(source: &Source, version: RubyVersion) -> u32 {
    Ast::parse_only(source, version)
}

/// The `config/default.yml` of each of [`gems`], as recorded in `tests/fixtures`.
///
/// # Panics
/// When one wasn't recorded.
pub fn gem_defaults(fixtures: &Path) -> Vec<String> {
    let read = |gem| {
        let file = fixtures.join(gem).join("default.yml");
        std::fs::read_to_string(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()))
    };
    gems().map(read).collect()
}

/// The config of a project in the working directory with this `.rubocop.yml`, and with these
/// gems for our cops that aren't RuboCop's own, each by its `config/default.yml`.
fn config(yaml: &str, gem_defaults: &[String]) -> Result<(Arc<Config>, Arc<CopSet>), ConfigError> {
    let env = Env::current().map_err(|error| ConfigError(error.to_string()))?;
    let file = (format!("{}/.rubocop.yml", env.cwd), yaml.to_owned());
    let core = Registry::core();
    let names = crate::cops::all().into_iter().map(|cop| cop.name);
    let others = names.filter(|name| core.index(name).is_none());
    let mut cops: Vec<_> = others
        .map(|name| (name.into(), CopInfo::default()))
        .collect();
    let gems = gem_defaults.iter().map(|default_yml| PluginConfig {
        name: "gem".into(),
        version: String::new(),
        default_yml: default_yml.as_str().into(),
        cops: std::mem::take(&mut cops),
    });
    let options = LoadOptions {
        files: Arc::new([file].into()),
        plugins: gems.collect(),
        ..LoadOptions::default()
    };
    let store = ConfigStore::new(env, options, None, false);
    let config = store.and_then(|mut store| store.for_cwd());
    let config = config.map_err(|error| ConfigError(error.to_string()))?;
    let cops = CopSet::new(config.clone(), &Selection::default());
    let cops = cops.map_err(|error| ConfigError(error.to_string()))?;
    Ok((config, Arc::new(cops)))
}

/// A scan for each built-in cop alone, with RuboCop's defaults, those of gems and this YAML.
///
/// # Errors
/// When the config is invalid.
pub fn built_in_scans(
    yaml: &str,
    gem_defaults: &[String],
) -> Result<Vec<(String, Scan)>, ConfigError> {
    let (config, cops) = config(yaml, gem_defaults)?;
    let scan = |def: CopDef| {
        let name = def.name.to_string();
        let cop = ActiveCop::new(0, &def, &config.cop(&name))?;
        let mut scan = Scan::of(vec![cop]);
        scan.names = Some(cops.clone());
        Ok((name, scan))
    };
    crate::cops::all().into_iter().map(scan).collect()
}

/// One scan for the built-in cops, with the same config: all of them, or
/// those that aren't off.
///
/// # Errors
/// When the config is invalid.
pub fn built_in_scan(yaml: &str, gem_defaults: &[String], all: bool) -> Result<Scan, ConfigError> {
    let (config, cops) = config(yaml, gem_defaults)?;
    let is_on = |def: &CopDef| config.cop(&def.name).get("Enabled") != Some(&Value::Bool(false));
    let defs = crate::cops::all().into_iter();
    let defs = defs.filter(|def| all || is_on(def)).enumerate();
    let active = defs.map(|(id, def)| ActiveCop::new(id, &def, &config.cop(&def.name)));
    let mut scan = Scan::of(active.collect::<Result<_, _>>()?);
    scan.names = Some(cops);
    Ok(scan)
}

/// Runs cops over trees that are already built.
pub struct Scan {
    plan: Plan,
    scanner: Scanner,
    calls: Vec<u64>,
    /// For cops that read directives.
    names: Option<Arc<CopSet>>,
    /// By the tree's address: the engine has them before the scan.
    directives: HashMap<usize, Directives>,
}

impl Scan {
    pub fn new<C: Cop + 'static>(cops: impl IntoIterator<Item = (String, C)>) -> Self {
        let cops = cops.into_iter();
        Self::of(
            cops.map(|(name, cop)| ActiveCop::plain(&name, cop))
                .collect(),
        )
    }

    fn of(cops: Vec<ActiveCop>) -> Self {
        Self {
            calls: vec![0; cops.len()],
            plan: Plan::new(cops),
            scanner: Scanner::default(),
            names: None,
            directives: HashMap::new(),
        }
    }

    /// Returns the number of offenses.
    pub fn run(&mut self, ast: &Ast) -> usize {
        let directives = self.names.as_ref().map(|cops| {
            let directives = self.directives.entry(std::ptr::from_ref(ast) as usize);
            let directives = directives.or_insert_with(|| {
                let source = ast.source();
                Directives::new(source.text(), ast.comments(), source.path(), cops, &|_| {
                    None
                })
            });
            directives.with_names(cops, |_, _| None)
        });
        let report = self.scanner.scan(
            ast,
            &self.plan,
            &|_| true,
            &|_, _, _| false,
            directives,
            None,
        );
        for (total, calls) in self.calls.iter_mut().zip(&self.scanner.calls) {
            *total += calls;
        }
        report.offenses.len()
    }

    /// How often each cop was called so far.
    pub fn calls(&self) -> impl Iterator<Item = (&str, u64)> {
        let names = self.plan.cops.iter().map(|cop| &**cop.name());
        names.zip(self.calls.iter().copied())
    }
}

/// Lints a project with its own config, as the command line does, but with these
/// cops alone. `each` gets a file, the cops that its config selects, whether we
/// have them or not, and what ours said.
///
/// # Errors
/// When the config is invalid, in words.
pub fn lint_project(
    cops: Vec<CopDef>,
    dir: &str,
    config: Option<&str>,
    threads: usize,
    mut each: impl FnMut(&str, Vec<&str>, Report),
) -> Result<(), String> {
    let mut env = Env::current().map_err(|error| error.to_string())?;
    env.cwd = dir.to_owned();
    let words = |error: crate::config::LoadError| error.to_string();
    let store = ConfigStore::new(
        env,
        LoadOptions::default(),
        config.filter(|path| !path.is_empty()),
        config == Some(""),
    );
    let mut store = store.map_err(words)?;
    let options = FindOptions {
        force_exclusion: false,
        only_recognized: false,
        stdin: false,
        newest_first: false,
    };
    let mut sets: HashMap<*const Config, Arc<CopSet>> = HashMap::new();
    let mut targets = Vec::new();
    for path in find_files(&mut store, &[], &options).map_err(words)? {
        let config = store.for_file(&path).map_err(words)?;
        let set = match sets.get(&Arc::as_ptr(&config)) {
            Some(set) => set.clone(),
            None => {
                let set = CopSet::new(config.clone(), &Selection::default()).map_err(words)?;
                sets.entry(Arc::as_ptr(&config))
                    .or_insert(Arc::new(set))
                    .clone()
            }
        };
        targets.push((path, set));
    }
    let native = Native::new(cops);
    let plans = Plans::new();
    let mut failed = Ok(());
    in_parallel(
        &targets,
        threads,
        |worker, (path, cops)| {
            let file = File {
                path,
                cops,
                bytes: std::fs::read(path).map_err(|error| error.to_string())?,
                ignore_directives: false,
                correcting: None,
            };
            native.inspect(worker, &plans, file)
        },
        |index, result| match result.unwrap_or_else(|panic| Err(panic.to_string())) {
            Ok(inspected) => {
                let (path, cops) = &targets[index];
                let mask = cops.for_file(path, &[]);
                each(path, cops.names(&mask).collect(), inspected.report);
                ControlFlow::Continue(())
            }
            Err(error) => {
                failed = Err(error);
                ControlFlow::Break(())
            }
        },
    );
    failed
}
