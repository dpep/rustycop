//! `--report-unused-todo-entries`: the `Exclude` entries of the todo file whose files
//! have no such offense any more. Those cops run again on just those files, with config
//! that lacks the entries.

use super::lint::{FileReport, Request, SYNTAX, Target};
use super::todo::TODO;
use super::{Files, Run, Stop};
use crate::config::glob::{PathPattern, is_glob};
use crate::config::{
    Config, ConfigStore, CopSet, FindOptions, LoadOptions, Map, Selection, Value, find_files, join,
    yaml,
};
use crate::directive::REDUNDANT_DISABLE;
use crate::fallback::{ConfigStates, Project};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::{self, Write};
use std::sync::Arc;

struct Entry {
    cop: String,
    /// As written.
    path: String,
}

pub(super) struct Audit {
    entries: Vec<Entry>,
    /// With config that lacks the entries.
    store: ConfigStore,
}

/// Reads the todo file. `None` if there isn't one.
///
/// # Errors
/// When it takes RuboCop, before anything is printed.
pub(super) fn prepare(run: &Run<'_>, config: &Config) -> Result<Option<Audit>, Stop> {
    let path = join(&run.env.cwd, TODO);
    if !std::path::Path::new(&path).exists() {
        return Ok(None);
    }
    let fail = |why: String| Stop::Message(format!("Error: cannot read {TODO}: {why}"));
    let text = std::fs::read_to_string(&path).map_err(|error| fail(error.to_string()))?;
    let mut todo = match yaml::parse(&text).map_err(fail)?.root {
        Value::Map(todo) => todo,
        _ => Map::new(),
    };
    let mut entries = Vec::new();
    let sections: Vec<(String, Map)> = todo
        .iter()
        .filter_map(|(cop, section)| Some((cop.to_string(), section.as_map()?.clone())))
        .collect();
    for (cop, mut section) in sections {
        let Some(Value::List(excluded)) = section.get("Exclude") else {
            continue;
        };
        if !cop.contains('/') || config.registry().is_department(&cop) {
            continue;
        }
        if config.registry().index(&cop).is_none() {
            if config.may_have_unknown_cops() {
                let reason = format!("only RuboCop knows if {cop} in {TODO} is a cop");
                return Err(Stop::HandOver(reason));
            }
            continue;
        }
        let (paths, others): (Vec<Value>, Vec<Value>) = excluded
            .clone()
            .into_iter()
            .partition(|entry| matches!(entry, Value::Str(_)));
        entries.extend(paths.into_iter().map(|path| Entry {
            cop: cop.clone(),
            path: path.to_string(),
        }));
        // An empty list still replaces the one from RuboCop's defaults.
        section.insert("Exclude", Value::List(others));
        todo.insert(cop, Value::Map(section));
    }
    let load = LoadOptions {
        plugins: run.linter.plugins(),
        files: Arc::new([(path, yaml::emit(&todo))].into()),
        ..run.options.load.clone()
    };
    let options = &run.options;
    let config_file = options.config.as_deref();
    let mut store = ConfigStore::new(
        run.env.clone(),
        load,
        config_file,
        options.force_default_config,
    )?;
    let without = store.for_cwd()?;
    let is_still_there = |entry: &&Entry| {
        let path = run.env.expand(&entry.path);
        let excluded = without
            .for_cop(&entry.cop)
            .get("Exclude")
            .map(Value::to_list);
        let mut excluded = excluded.iter().flatten();
        excluded.any(|value| run.env.expand(&value.to_string()) == path)
    };
    if let Some(Entry { cop, path }) = entries.iter().find(is_still_there) {
        let reason = format!("the config of {cop} excludes {path} twice");
        return Err(Stop::HandOver(reason));
    }
    Ok(Some(Audit { entries, store }))
}

impl Audit {
    fn unused(mut self, run: &Run<'_>) -> Result<Vec<Entry>, Stop> {
        let mut files_of = Vec::new();
        for entry in &self.entries {
            files_of.push(files(&entry.path, &mut self.store, run)?);
        }
        let paths: BTreeSet<&String> = files_of.iter().flatten().collect();
        if paths.is_empty() {
            return Ok(self.entries);
        }
        let paths: Vec<String> = paths.into_iter().cloned().collect();
        let mut cops: Vec<String> = self.entries.iter().map(|entry| entry.cop.clone()).collect();
        // The runner adds these, and there is none in an audit.
        cops.retain(|cop| ![SYNTAX, REDUNDANT_DISABLE].contains(&cop.as_str()));
        cops.sort_unstable();
        cops.dedup();
        cops.insert(0, SYNTAX.into());
        let as_configured = Selection {
            safe: run.options.selection.safe,
            disable_pending: run.options.selection.disable_pending,
            ..Selection::default()
        };
        let selection = Selection {
            only: Some(cops),
            ..as_configured.clone()
        };
        let options = run.options.for_other_files(paths.clone(), selection);
        let run = Run {
            options,
            style: run.style,
            stdin: None,
            env: run.env,
            linter: run.linter,
            version: run.version,
            changed: None,
            has_started: Cell::new(false),
            corrected: RefCell::default(),
            cached: Cell::default(),
            disagreement: Default::default(),
        };
        let states = ConfigStates {
            first: self.store.files(),
            late: self.store.files(),
            loaded_first: Vec::new(),
        };
        let config = self.store.for_cwd()?;
        let mut project = Files {
            store: &mut self.store,
            selection: run.options.selection.clone(),
            paths: &run.options.paths,
            by_config: HashMap::new(),
        };
        let targets = paths.into_iter().map(|path| {
            Ok(Target {
                cops: project.cops_for(&path)?,
                path,
                text: None,
            })
        });
        let targets: Vec<Target> = targets.collect::<Result<_, Stop>>()?;
        let request = Request {
            ignore_directives: run.options.ignore_disable_comments,
            ..Request::default()
        };
        let mut enabled: HashMap<*const Config, CopSet> = HashMap::new();
        let mut offending: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        let reports = run.reports(
            &config,
            &targets,
            &request,
            &mut project,
            Some(states),
            None,
        )?;
        for (target, report) in reports {
            let config = &target.cops.config;
            // `only` has cops run that config switches off. RuboCop doesn't audit those, even if
            // the command line names them.
            let enabled = match enabled.entry(Arc::as_ptr(config)) {
                std::collections::hash_map::Entry::Occupied(known) => known.into_mut(),
                std::collections::hash_map::Entry::Vacant(new) => {
                    new.insert(CopSet::new(config.clone(), &as_configured)?)
                }
            };
            let FileReport { offenses, .. } = report;
            let cops = offenses.iter().filter(|o| o.suppressed.is_none());
            let cops = cops.map(|offense| offense.cop.to_string());
            let cops = cops.filter(|cop| enabled.is_enabled(cop));
            offending.insert(target.path, cops.collect());
        }
        let is_needed = |entry: &Entry, files: &BTreeSet<String>| {
            let mut found = files.iter().filter_map(|path| offending.get(path));
            found.any(|cops| cops.contains(&entry.cop))
        };
        let entries = self.entries.into_iter().zip(files_of);
        let unused = entries.filter(|(entry, files)| !is_needed(entry, files));
        Ok(unused.map(|(entry, _)| entry).collect())
    }
}

/// What the entry covers now.
fn files(written: &str, store: &mut ConfigStore, run: &Run<'_>) -> Result<BTreeSet<String>, Stop> {
    let path = run.env.expand(written);
    let mut files = BTreeSet::new();
    if std::path::Path::new(&path).is_file() {
        files.insert(path.clone());
    }
    if !is_glob(written) {
        return Ok(files);
    }
    let fixed: Vec<&str> = written
        .split('/')
        .take_while(|part| !is_glob(part))
        .collect();
    let dir = match &fixed[..] {
        [] => run.env.cwd.clone(),
        [""] => "/".into(),
        fixed => run.env.expand(&fixed.join("/")),
    };
    if !std::path::Path::new(&dir).is_dir() {
        return Ok(files);
    }
    let pattern = PathPattern::new(&Value::Str(path), run.env).map_err(Stop::Message)?;
    let found = find_files(store, &[dir], &FindOptions::default())?;
    files.extend(found.into_iter().filter(|file| pattern.matches(file)));
    Ok(files)
}

/// Prints the unused entries. `Ok(false)` if there are any.
pub(super) fn report(
    audit: Option<Audit>,
    run: &Run<'_>,
    err: &mut dyn Write,
) -> Result<bool, Stop> {
    let style = run.style;
    let Some(audit) = audit else {
        let message = format!("No `{TODO}` found; nothing to audit.");
        writeln!(err, "{}", style.yellow(&message))?;
        return Ok(true);
    };
    let unused = audit.unused(run).map_err(|stop| match stop {
        // Results are out, so RuboCop can't take over.
        Stop::HandOver(why) => Stop::Message(format!("Error: cannot audit `{TODO}`: {why}")),
        stop => stop,
    })?;
    if unused.is_empty() {
        return Ok(true);
    }
    print(&unused, style, err)?;
    Ok(false)
}

fn print(unused: &[Entry], style: super::Style, err: &mut dyn Write) -> io::Result<()> {
    let entries = if unused.len() == 1 {
        "entry"
    } else {
        "entries"
    };
    let count = unused.len();
    let title = format!("\n{count} unused todo {entries} found in `{TODO}`:");
    writeln!(err, "{}", style.red(&title))?;
    for Entry { cop, path } in unused {
        writeln!(err, "  {cop}: {path}")?;
    }
    Ok(())
}
