//! Loading and inheriting config files. Follows `ConfigLoader`,
//! `ConfigLoaderResolver` and the plugin `ConfigurationIntegrator`.

use super::compact;
use super::gems::{self, Gems, InstalledGem};
use super::glob::{dir_glob, fnmatch, is_glob};
use super::merge::{
    MergeOptions, apply_preview, merge, override_department_setting_for_cops,
    override_enabled_for_disabled_departments, union, with_preview_exclude,
};
use super::obsoletion::Obsoletions;
use super::origin::{self, POINTER};
use super::paths::{
    Env, ascend, basename, dirname, exists, expand_from, find_last_upwards, is_absolute, is_remote,
    join, relative,
};
use super::registry::{CopInfo, Registry, RubyVersion, ruby_version};
use super::ruby_cops;
use super::target::{self, Place, TargetRuby};
use super::validate;
use super::value::{Map, Value};
use super::yaml;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

pub(crate) const DOTFILE: &str = ".rubocop.yml";
/// Stands for RuboCop's own `config/default.yml`.
pub(crate) const DEFAULT_FILE: &str = "config/default.yml";
/// Its content. See `compact`.
pub(super) const DEFAULTS: &str = include_str!("data/default.txt");

/// Why a config can't be used. RuboCop prints most of these after `Error: `.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum LoadError {
    Invalid(String),
    /// Printed bare.
    NotFound(String),
    /// We don't find some code, and Ruby might. Printed bare.
    CannotLoad(String),
    /// Fine for RuboCop, but it takes Ruby to read.
    NeedsRuby(String),
}

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Invalid(message) => write!(f, "Error: {message}"),
            Self::NotFound(message) | Self::CannotLoad(message) => f.write_str(message),
            Self::NeedsRuby(what) => {
                write!(
                    f,
                    "Error: {what}. RustyCop can't read that without RuboCop."
                )
            }
        }
    }
}

pub(crate) fn invalid<T>(message: impl Into<String>) -> Result<T, LoadError> {
    Err(LoadError::Invalid(message.into()))
}

fn cannot_load<T>(feature: &str) -> Result<T, LoadError> {
    Err(LoadError::CannotLoad(format!(
        "cannot load such file -- {feature}"
    )))
}

/// Cops for which a gem's main file sets the first Ruby: rubocop-rails has `Style/HashExcept` for
/// older ones too, as Rails brings its own `Hash#except`.
fn oldest_rubies(code: &str) -> Vec<(String, RubyVersion)> {
    let lines = code.lines().filter_map(|line| {
        let call = line.strip_prefix("RuboCop::Cop::")?;
        let (cop, version) = call.split_once(".minimum_target_ruby_version(")?;
        Some((
            cop.replace("::", "/"),
            ruby_version(version.strip_suffix(')')?)?,
        ))
    });
    lines.collect()
}

/// The cops that a gem's `default.yml` names.
fn cops_in(defaults: &Map) -> impl Iterator<Item = &str> {
    let is_department = |key: &str| {
        let prefix = format!("{key}/");
        defaults.keys().any(|other| other.starts_with(&prefix))
    };
    let names = defaults.keys().filter(|key| key.contains('/'));
    names.filter(move |key| !is_department(key))
}

/// Text by absolute path.
pub(crate) type ConfigFiles = Arc<BTreeMap<String, String>>;

/// Command line switches that change how config is read.
#[derive(Clone, Debug, Default)]
pub(crate) struct LoadOptions {
    pub(crate) enable_all_cops: bool,
    pub(crate) disable_all_cops: bool,
    pub(crate) ignore_parent_exclusion: bool,
    pub(crate) ignore_unrecognized_cops: bool,
    pub(crate) preview: Option<bool>,
    pub(crate) plugins: Arc<[PluginConfig]>,
    /// The gem of a RuboCop that isn't the reference, whose defaults count then.
    pub(crate) rubocop: Option<String>,
    /// Config files as they are to be, by absolute path. They count instead of
    /// what is on disk, which may be nothing.
    pub(crate) files: ConfigFiles,
}

/// What a plugin compiled into this program adds to config.
#[derive(Clone, Debug)]
pub(crate) struct PluginConfig {
    pub(crate) name: String,
    pub(crate) version: String,
    pub(crate) default_yml: String,
    pub(crate) cops: Vec<(String, CopInfo)>,
}

/// An extension: a plugin, or Ruby code named by `require`.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Extension {
    pub(crate) name: String,
    /// `None` for Ruby code outside a gem.
    pub(crate) version: Option<String>,
    /// What it may define, as far as its text shows. Gems are not read.
    pub(crate) constants: Option<BTreeSet<String>>,
}

/// RuboCop's defaults, with those of every loaded extension.
#[derive(Clone, Debug)]
pub(crate) struct Defaults {
    pub(crate) hash: Map,
    pub(crate) registry: Registry,
    pub(crate) obsoletions: Obsoletions,
    pub(crate) extensions: Vec<Extension>,
    /// Ruby code we can't run was loaded, so an unknown cop may be real.
    pub(crate) opaque: bool,
    /// Gems and plugins with defaults of their own, and where these are
    /// written: a file, or nowhere for a plugin in this program.
    pub(crate) sources: Vec<(String, Option<String>)>,
}

/// A loaded file before RuboCop's defaults are added.
#[derive(Clone, Debug)]
pub(crate) struct Layer {
    pub(crate) hash: Map,
    pub(crate) path: String,
}

pub(crate) struct Loader {
    pub(crate) env: Env,
    pub(crate) options: LoadOptions,
    pub(crate) defaults: Arc<Defaults>,
    /// For stderr, in RuboCop's words.
    pub(crate) warnings: Vec<String>,
    project_root: Option<Option<String>>,
    gems: Option<Gems>,
    /// RuboCop's own defaults, if this program has plugins.
    core: Option<Map>,
    /// `AllCops` keys set by the plugins of one list: the first one wins.
    plugin_all_cops: Vec<String>,
    /// The files that each file inherits from, in order.
    pub(crate) parents: BTreeMap<String, Vec<String>>,
    /// The target that files around the config give, when config has none.
    found_rubies: HashMap<String, TargetRuby>,
}

impl Loader {
    pub(crate) fn new(env: Env, options: LoadOptions) -> Result<Self, LoadError> {
        let of_gem = |gem: &String, name: &str| {
            let path = join(gem, name);
            let text = std::fs::read_to_string(&path);
            text.map_err(|error| LoadError::CannotLoad(format!("{path}: {error}")))
        };
        let (defaults, obsoletions) = match &options.rubocop {
            None => (compact::read(DEFAULTS), Obsoletions::core()),
            Some(gem) => {
                let rules = of_gem(gem, "config/obsoletion.yml")?;
                let rules = Obsoletions::from_text(&rules).map_err(LoadError::Invalid)?;
                let defaults = yaml::parse(&of_gem(gem, DEFAULT_FILE)?);
                (defaults.map_err(LoadError::Invalid)?.root, rules)
            }
        };
        let Value::Map(mut hash) = defaults else {
            return invalid("malformed defaults");
        };
        let registry = match &options.rubocop {
            None => Registry::core(),
            Some(_) => Registry::core().with_names(cops_in(&hash)),
        };
        absolute_excludes(&mut hash, &env.cwd)?;
        let plugins = options.plugins.clone();
        let mut loader = Self {
            env,
            options,
            defaults: Arc::new(Defaults {
                hash,
                registry,
                obsoletions,
                extensions: Vec::new(),
                opaque: false,
                sources: Vec::new(),
            }),
            warnings: Vec::new(),
            project_root: None,
            gems: None,
            core: None,
            plugin_all_cops: Vec::new(),
            parents: BTreeMap::new(),
            found_rubies: HashMap::new(),
        };
        if !plugins.is_empty() {
            loader.core = Some(loader.defaults.hash.clone());
        }
        for plugin in &*plugins {
            loader.integrate_plugin(plugin)?;
        }
        Ok(loader)
    }

    /// Config that names the plugin later finds it loaded, as with a gem.
    fn integrate_plugin(&mut self, plugin: &PluginConfig) -> Result<(), LoadError> {
        let name = &plugin.name;
        let parsed = yaml::parse(&plugin.default_yml);
        let root = parsed
            .map_err(|error| LoadError::Invalid(format!("{name}: {error}")))?
            .root;
        let Value::Map(config) = root else {
            return invalid(format!("{name}: its defaults are not a mapping"));
        };
        let defaults = Arc::make_mut(&mut self.defaults);
        for (cop, info) in &plugin.cops {
            defaults.registry.add(cop, info.clone());
        }
        let extension = Extension {
            name: name.clone(),
            version: Some(plugin.version.clone()),
            constants: None,
        };
        self.add_plugin_defaults(config)?;
        let defaults = Arc::make_mut(&mut self.defaults);
        defaults.extensions.push(extension);
        defaults.sources.push((name.clone(), None));
        Ok(())
    }

    fn add_plugin_defaults(&mut self, mut config: Map) -> Result<(), LoadError> {
        let all_cops = self.defaults.hash.section("AllCops").cloned();
        let added = config.section("AllCops").cloned();
        let merged = merge_all_cops(
            all_cops.unwrap_or_default(),
            added.as_ref(),
            &mut self.plugin_all_cops,
        );
        config.insert("AllCops", Value::Map(merged));
        absolute_excludes(&mut config, &self.env.cwd)?;
        let merged = self.merge_with_defaults(config, false, false);
        let defaults = Arc::make_mut(&mut self.defaults);
        defaults.hash = merge_plugin_config(&defaults.hash, merged);
        Ok(())
    }

    /// The directory of the topmost Gemfile above the working directory.
    pub(crate) fn project_root(&mut self) -> Option<String> {
        let cwd = &self.env.cwd;
        self.project_root
            .get_or_insert_with(|| {
                find_last_upwards("Gemfile", cwd, None)
                    .or_else(|| find_last_upwards("gems.rb", cwd, None))
                    .map(|path| dirname(&path).to_string())
            })
            .clone()
    }

    /// See `origin::pointer`.
    pub(crate) fn pointer(&self, file: &str, section: &str, key: &str) -> String {
        origin::pointer(
            &self.options.files,
            &self.parents,
            &self.env,
            file,
            section,
            key,
        )
    }

    /// The config file for files in `dir`.
    pub(crate) fn find_config(&mut self, dir: &str) -> String {
        let root = self.project_root();
        if let Some(path) = self.dotfiles(dir, root.as_deref()).next() {
            return path;
        }
        let env = &self.env;
        let mut candidates = Vec::new();
        if let Some(root) = &root {
            candidates.push(join(root, ".config/.rubocop.yml"));
            candidates.push(join(root, ".config/rubocop/config.yml"));
        }
        if let Some(home) = env.home() {
            candidates.push(join(home, DOTFILE));
        }
        let xdg = env.expand(env.var("XDG_CONFIG_HOME").unwrap_or("~/.config"));
        candidates.push(join(&xdg, "rubocop/config.yml"));
        candidates
            .into_iter()
            .find(|path| self.has(path))
            .unwrap_or_else(|| DEFAULT_FILE.into())
    }

    /// Those at and above `dir`, nearest first.
    fn dotfiles<'a>(
        &'a self,
        dir: &'a str,
        root: Option<&'a str>,
    ) -> impl Iterator<Item = String> + 'a {
        let paths = ascend(dir, root).map(|dir| join(dir, DOTFILE));
        paths.filter(|path| self.has(path))
    }

    /// Whether there is such a config file.
    fn has(&self, path: &str) -> bool {
        self.options.files.contains_key(path) || exists(path)
    }

    /// The config files that a glob in the working directory finds.
    fn glob(&self, pattern: &str) -> Vec<String> {
        let cwd = &self.env.cwd;
        let mut found = dir_glob(pattern, cwd);
        let count = found.len();
        for path in self.options.files.keys() {
            let path = match is_absolute(pattern) {
                true => path.clone(),
                false => relative(path, cwd),
            };
            if fnmatch(pattern, &path, false) && !found.contains(&path) {
                found.push(path);
            }
        }
        if found.len() > count {
            found.sort_unstable();
        }
        found
    }

    pub(crate) fn base_dir(&self, path: &str) -> String {
        base_dir(path, &self.env)
    }

    pub(crate) fn target_ruby(&mut self, hash: &Map, path: Option<&str>) -> TargetRuby {
        let root = self.project_root();
        let base = path.map_or_else(|| self.env.cwd.clone(), |path| self.base_dir(path));
        let place = Place {
            env: &self.env,
            path,
            base_dir: &base,
            project_root: root.as_deref(),
        };
        target::configured_ruby(hash.section("AllCops"), &place).unwrap_or_else(|| {
            let find = || target::discovered_ruby(&place);
            self.found_rubies
                .entry(base.clone())
                .or_insert_with(find)
                .clone()
        })
    }

    /// `ConfigLoader.load_file`: one file and everything it inherits.
    pub(crate) fn load_file(&mut self, path: &str, check: bool) -> Result<Layer, LoadError> {
        let hash = self.read(path)?;
        self.load_content(hash, path, check)
    }

    /// `load_file`, given what is in the file.
    fn load_content(&mut self, mut hash: Map, path: &str, check: bool) -> Result<Layer, LoadError> {
        let plugins = hash.remove("plugins").map(|v| v.to_list());
        self.load_plugins(&plugins.unwrap_or_default(), path)?;
        let mut required = hash.remove("require").map(|v| v.to_list());
        // For RuboCop, to start us.
        if let Some(required) = &mut required {
            required.retain(|name| name.as_str() != Some("rustycop/takeover"));
        }
        self.load_required(&required.unwrap_or_default(), path)?;

        self.add_gem_parents(&mut hash, path)?;
        self.inherit(&mut hash, path)?;
        hash.remove("inherit_from");
        self.qualify_keys(&mut hash, path)?;

        if check {
            self.check(&mut hash, path)?;
        }
        Ok(Layer {
            hash,
            path: path.into(),
        })
    }

    fn read(&mut self, path: &str) -> Result<Map, LoadError> {
        let Ok(bytes) = read(&self.options.files, path) else {
            return Err(LoadError::NotFound(format!(
                "Configuration file not found: {path}"
            )));
        };
        let text = String::from_utf8_lossy(&bytes);
        let smart = self.env.smart(path);
        let text = without_erb(&text)
            .ok_or_else(|| LoadError::NeedsRuby(format!("{smart} contains ERB")))?;
        let document =
            yaml::parse(&text).map_err(|e| LoadError::Invalid(format!("({path}): {e}")))?;
        for (key, first, second) in document.duplicates {
            self.warnings.push(format!(
                "{smart}:{first}: `{key}` is concealed by line {second}"
            ));
        }
        match document.root {
            Value::Map(map) => Ok(map),
            value if !value.is_truthy() => Ok(Map::new()),
            _ => invalid(format!("Malformed configuration in {path}")),
        }
    }

    fn load_plugins(&mut self, plugins: &[Value], path: &str) -> Result<(), LoadError> {
        self.plugin_all_cops.clear();
        for plugin in plugins {
            let (name, options) = match plugin {
                Value::Str(name) => (name.clone(), None),
                Value::Map(map) => {
                    let Some((name, options)) = map.iter().next() else {
                        continue;
                    };
                    (name.to_string(), options.as_map())
                }
                other => {
                    return invalid(format!("unexpected plugin {} in {path}", other.inspect()));
                }
            };
            let option = |key| options.and_then(|options| options.get(key));
            if option("enabled").is_some_and(|enabled| !enabled.is_truthy()) {
                continue;
            }
            let file = option("require_path")
                .and_then(Value::as_str)
                .unwrap_or(&name);
            self.load_extension(&name, file, path, true)?;
        }
        Ok(())
    }

    fn load_required(&mut self, features: &[Value], path: &str) -> Result<(), LoadError> {
        for feature in features {
            let Some(feature) = feature.as_str() else {
                return invalid(format!(
                    "unexpected `require` {} in {path}",
                    feature.inspect()
                ));
            };
            self.load_extension(feature, feature, path, false)?;
        }
        Ok(())
    }

    /// A gem contributes its config. Other Ruby code can't be run here: its
    /// cops are found by reading it, and they go to RuboCop.
    fn load_extension(
        &mut self,
        name: &str,
        file: &str,
        config: &str,
        as_plugin: bool,
    ) -> Result<(), LoadError> {
        if self.defaults.extensions.iter().any(|e| e.name == name) {
            return self.integrate_twin(name);
        }
        let gem = if file.contains('/') {
            None
        } else {
            self.find_gem(name)?
        };
        if let Some(gem) = gem {
            if gem.is_plugin && !as_plugin {
                self.warnings.push(format!(
                    "{name} extension supports plugin, specify `plugins: {name}` instead of \
                     `require: {name}` in {config}.\nFor more information, see \
                     https://docs.rubocop.org/rubocop/plugin_migration_guide.html."
                ));
            }
            return self.integrate_gem(&gem);
        }
        let key = if as_plugin { "plugins" } else { "require" };
        if as_plugin && !file.contains('/') {
            let at = self.pointer(config, key, "");
            let help = gems::how_to_install(name, &self.env);
            return cannot_load(&format!("{name}{at}{POINTER}{help}"));
        }

        let dir = if as_plugin {
            &self.env.cwd
        } else {
            dirname(config)
        };
        let source = expand_from(file, dir);
        let source = if exists(&source) && source.ends_with(".rb") {
            source
        } else {
            format!("{source}.rb")
        };
        if file.starts_with(['.', '/']) && !exists(&source) {
            let at = self.pointer(config, key, "");
            return cannot_load(&format!("{}{at}", join(dir, file)));
        }
        let defaults = Arc::make_mut(&mut self.defaults);
        for cop in ruby_cops::scan(&source) {
            defaults.registry.add(
                &cop.name,
                CopInfo {
                    corrects: Some(cop.corrects),
                    min_ruby: None,
                    max_ruby: None,
                    origin: Some(source.clone()),
                },
            );
        }
        defaults.opaque = true;
        defaults.extensions.push(Extension {
            name: name.into(),
            version: None,
            constants: ruby_cops::constants(&source),
        });
        Ok(())
    }

    /// For a plugin of this program that is a gem as well: RuboCop reads the gem's
    /// defaults, so these count. It runs the gem's other cops.
    fn integrate_twin(&mut self, name: &str) -> Result<(), LoadError> {
        let plugins = self.options.plugins.clone();
        let plugin = plugins.iter().find(|plugin| plugin.name == name);
        let mut sources = self.defaults.sources.iter();
        let is_done = !sources.any(|(source, file)| source == name && file.is_none());
        let (Some(plugin), Some(core), false) = (plugin, self.core.clone(), is_done) else {
            return Ok(());
        };
        let Some(gem) = self.find_gem(name)? else {
            return Ok(());
        };
        let theirs: BTreeSet<String> = gem_cops(&gem).into_iter().map(|cop| cop.name).collect();
        let file = join(&gem.dir, "config/default.yml");
        let has_defaults = exists(&file);
        let listed = match has_defaults {
            true => self.read(&file)?,
            false => Map::new(),
        };
        let is_theirs = |cop: &str| theirs.contains(cop) || listed.section(cop).is_some();
        let ours = plugin.cops.iter().map(|(cop, _)| cop.as_str());
        let missing: Vec<&str> = ours.filter(|cop| !is_theirs(cop)).collect();
        if !missing.is_empty() {
            self.warnings.push(format!(
                "{name}: this program has {}, and the gem {} doesn't, so RuboCop lacks {}.",
                missing.join(", "),
                gem.version,
                if missing.len() == 1 { "it" } else { "them" },
            ));
        }
        if !has_defaults {
            let defaults = Arc::make_mut(&mut self.defaults);
            for cop in gem_cops(&gem) {
                defaults
                    .registry
                    .add(&cop.name, info_in(&gem, Some(cop.corrects)));
            }
            return Ok(());
        }
        let defaults = Arc::make_mut(&mut self.defaults);
        defaults
            .extensions
            .retain(|extension| extension.name != name);
        defaults.sources.retain(|(source, _)| source != name);
        let Value::Map(own) = yaml::parse(&plugin.default_yml)
            .map_err(LoadError::Invalid)?
            .root
        else {
            return Ok(());
        };
        // A cop that the gem lacks has no other defaults.
        let is_replaced = |section: &&str| *section != "AllCops" && !missing.contains(section);
        for section in own.keys().filter(is_replaced) {
            restore(&mut defaults.hash, &core, section);
        }
        if let (Some(Value::Map(all)), Some(core), Some(settings)) = (
            defaults.hash.get_mut("AllCops"),
            core.section("AllCops"),
            own.section("AllCops"),
        ) {
            settings.keys().for_each(|key| restore(all, core, key));
        }
        self.integrate_gem(&gem)
    }

    pub(crate) fn find_gem(&mut self, name: &str) -> Result<Option<InstalledGem>, LoadError> {
        let env = &self.env;
        let gems = self.gems.get_or_insert_with(|| Gems::new(env));
        let found = gems.find(name, env);
        found.map_err(|message| LoadError::CannotLoad(format!("Error: {message}")))
    }

    fn integrate_gem(&mut self, gem: &InstalledGem) -> Result<(), LoadError> {
        let file = join(&gem.dir, "config/default.yml");
        let extension = Extension {
            name: gem.name.clone(),
            version: Some(gem.version.clone()),
            constants: None,
        };
        if !exists(&file) {
            let defaults = Arc::make_mut(&mut self.defaults);
            defaults.opaque = true;
            defaults.extensions.push(extension);
            return Ok(());
        }
        // Registered first, so its own names are not taken for misplaced ones.
        let mut config = self.read(&file)?;
        let known: Vec<&str> = cops_in(&config).collect();
        let defaults = Arc::make_mut(&mut self.defaults);
        let info = |corrects| info_in(gem, corrects);
        for cop in &known {
            defaults.registry.add(cop, info(None));
        }
        for cop in ruby_cops::scan_gem(&gem.dir, &known) {
            defaults.registry.add(&cop.name, info(Some(cop.corrects)));
        }
        if gem.is_plugin {
            let config = self.load_content(config, &file, false)?.hash;
            self.add_plugin_defaults(config)?;
        } else {
            // `inject_defaults!`, the older way, reads the file without inheritance.
            absolute_excludes(&mut config, &self.env.cwd)?;
            let merged = self.merge_with_defaults(config, true, false);
            Arc::make_mut(&mut self.defaults).hash = merged;
        }
        let obsoletion = std::fs::read_to_string(join(&gem.dir, "config/obsoletion.yml"));
        let main = std::fs::read_to_string(join(&gem.dir, &format!("lib/{}.rb", gem.name)));
        let defaults = Arc::make_mut(&mut self.defaults);
        for (cop, version) in oldest_rubies(&main.unwrap_or_default()) {
            defaults.registry.set_min_ruby(&cop, version);
        }
        if let Ok(text) = obsoletion {
            defaults
                .obsoletions
                .add(&text)
                .map_err(LoadError::Invalid)?;
        }
        defaults.extensions.push(extension);
        defaults.sources.push((gem.name.clone(), Some(file)));
        Ok(())
    }

    /// Turns `inherit_gem` into the first entries of `inherit_from`.
    fn add_gem_parents(&mut self, hash: &mut Map, path: &str) -> Result<(), LoadError> {
        let Some(Value::Map(gems)) = hash.remove("inherit_gem") else {
            return Ok(());
        };
        let mut parents = hash
            .get("inherit_from")
            .map(Value::to_list)
            .unwrap_or_default();
        for (name, paths) in gems {
            if name == "rubocop" {
                return invalid("can't inherit configuration from the rubocop gem");
            }
            let Some(gem) = self.find_gem(&name)? else {
                return Err(LoadError::CannotLoad(format!(
                    "Error: Unable to find gem {name}; is the gem installed?{}{POINTER}{}",
                    self.pointer(path, "inherit_gem", &name),
                    gems::how_to_install(&name, &self.env)
                )));
            };
            let paths = paths.to_list();
            let paths = paths.iter().filter_map(Value::as_str);
            let paths: Vec<Value> = paths.map(|path| Value::Str(join(&gem.dir, path))).collect();
            parents.splice(0..0, paths);
        }
        hash.insert("inherit_from", Value::List(parents));
        Ok(())
    }

    fn inherit(&mut self, hash: &mut Map, path: &str) -> Result<(), LoadError> {
        let parents = hash
            .get("inherit_from")
            .map(Value::to_list)
            .unwrap_or_default();
        let mut bases = Vec::new();
        for parent in &parents {
            let Some(parent) = parent.as_str() else {
                continue;
            };
            if is_remote(parent) {
                let path = self.env.smart(path);
                return Err(LoadError::NeedsRuby(format!(
                    "{path} inherits from {parent}"
                )));
            }
            // Globs are relative to the working directory, and what they find
            // is then read relative to this file.
            let files = if is_glob(parent) {
                self.glob(parent)
            } else {
                vec![parent.into()]
            };
            for file in files {
                let base = self.load_file(&expand_from(&file, dirname(path)), true);
                bases.push(base.map_err(|error| match error {
                    LoadError::NotFound(message) if !message.contains(POINTER) => {
                        let at = self.pointer(path, "inherit_from", "");
                        let at = if at.is_empty() {
                            at
                        } else {
                            format!("{at} inherits from it")
                        };
                        LoadError::NotFound(format!("{message}{at}"))
                    }
                    error => error,
                })?);
            }
        }
        if !bases.is_empty() {
            let files = bases.iter().map(|base| base.path.clone()).collect();
            self.parents.insert(path.into(), files);
        }
        let preview = self.inherited_preview(hash, &bases);
        for base in bases.iter().rev() {
            override_department_setting_for_cops(&base.hash, hash);
            override_enabled_for_disabled_departments(&base.hash, hash);
            for (key, value) in base.hash.iter() {
                let Value::Map(section) = value else {
                    continue;
                };
                let old = hash.get(key);
                let only_base_includes = section.contains_key("Include")
                    && !old
                        .and_then(Value::as_map)
                        .and_then(|old| old.get("Include"))
                        .is_some_and(Value::is_truthy);
                let mut merged = match old {
                    None => section.clone(),
                    Some(Value::Map(old)) => {
                        let mode = old.section("inherit_mode");
                        let mode = mode.or_else(|| hash.section("inherit_mode"));
                        let mode =
                            with_preview_exclude(&mode.cloned().unwrap_or_default(), preview);
                        let options = MergeOptions {
                            inherit_mode: Some(&mode),
                            unset_nil: false,
                        };
                        merge(section, old, options)
                    }
                    Some(other) => {
                        let file = path;
                        let path = self.env.smart(path);
                        let at = self.pointer(file, key, "");
                        return Err(validate::bad_section(key, other, &path, &at));
                    }
                };
                if only_base_includes {
                    rebase_includes(&mut merged, &base.path, path);
                }
                hash.insert(key, Value::Map(merged));
            }
        }
        Ok(())
    }

    fn inherited_preview(&self, hash: &Map, bases: &[Layer]) -> bool {
        self.options.preview.unwrap_or_else(|| {
            std::iter::once(hash)
                .chain(bases.iter().rev().map(|base| &base.hash))
                .find_map(|hash| hash.section("AllCops")?.get("Preview"))
                == Some(&Value::Bool(true))
        })
    }

    /// Gives bare cop names their department.
    fn qualify_keys(&mut self, hash: &mut Map, path: &str) -> Result<(), LoadError> {
        let keys: Vec<String> = hash.keys().map(str::to_string).collect();
        let smart = self.env.smart(path);
        for key in keys {
            if self.defaults.obsoletions.names_cop(&key) {
                continue;
            }
            let qualified = self.defaults.registry.qualify(&key, &smart, true);
            let qualified = qualified.map_err(LoadError::Invalid)?;
            self.warnings.extend(qualified.warnings);
            if qualified.name != key
                && let Some(value) = hash.remove(&key)
            {
                hash.insert(qualified.name, value);
            }
        }
        Ok(())
    }

    /// `Config#check`
    fn check(&mut self, hash: &mut Map, path: &str) -> Result<(), LoadError> {
        if let Some(Value::Map(all_cops)) = hash.get_mut("AllCops") {
            for key in ["Exclude", "Include"] {
                let plural = format!("{key}s");
                if let Some(value) = all_cops.remove(&plural) {
                    all_cops.insert(key, value);
                    self.warnings.push(format!(
                        "{path} - AllCops/{plural} was renamed to AllCops/{key}"
                    ));
                }
            }
        }
        validate::validate(self, hash, path)?;
        absolute_excludes(hash, &self.base_dir(path))
    }

    /// `ConfigLoader.merge_with_default`
    pub(crate) fn merge_with_defaults(
        &self,
        mut config: Map,
        unset_nil: bool,
        resolve_preview: bool,
    ) -> Map {
        let all_cops = config.section("AllCops");
        let setting = |key| {
            all_cops
                .and_then(|a| a.get(key))
                .is_some_and(Value::is_truthy)
        };
        let preview = resolve_preview
            && self.options.preview.unwrap_or_else(|| {
                all_cops.and_then(|a| a.get("Preview")) == Some(&Value::Bool(true))
            });
        let (disable, enable) = if self.options.disable_all_cops || self.options.enable_all_cops {
            (self.options.disable_all_cops, self.options.enable_all_cops)
        } else {
            (setting("DisabledByDefault"), setting("EnabledByDefault"))
        };

        let mut defaults = self.defaults.hash.clone();
        if resolve_preview {
            apply_preview(&mut defaults, preview);
        }
        if disable || enable {
            set_all_enabled(&mut defaults, !disable);
        }
        if disable {
            self.handle_disabled_by_default(&mut config, &mut defaults);
        }
        override_enabled_for_disabled_departments(&defaults, &mut config);

        let mode = config.section("inherit_mode").cloned().unwrap_or_default();
        let mode = with_preview_exclude(&mode, preview);
        let options = MergeOptions {
            inherit_mode: Some(&mode),
            unset_nil,
        };
        merge(&defaults, &config, options)
    }

    /// Only what the config names stays on. A department that is switched on
    /// gets its real defaults back.
    fn handle_disabled_by_default(&self, config: &mut Map, defaults: &mut Map) {
        let departments = config.iter().filter(|(key, section)| {
            let enabled = section.as_map().and_then(|section| section.get("Enabled"));
            !key.contains('/') && enabled.is_some_and(Value::is_truthy)
        });
        for (department, _) in departments {
            for (cop, options) in defaults.iter_mut() {
                let inside = cop
                    .strip_prefix(department)
                    .is_some_and(|rest| rest.starts_with('/'));
                let real = self
                    .defaults
                    .hash
                    .section(cop)
                    .and_then(|o| o.get("Enabled"));
                if let (true, Value::Map(options), Some(real)) = (inside, options, real) {
                    options.insert("Enabled", real.clone());
                }
            }
        }
        for (_, section) in config.iter_mut() {
            if let Value::Map(section) = section
                && !section.contains_key("Enabled")
            {
                section.insert("Enabled", Value::Bool(true));
            }
        }
    }

    /// The defaults on their own, for a project without config.
    pub(crate) fn plain_defaults(&self) -> Map {
        let mut hash = self.defaults.hash.clone();
        apply_preview(&mut hash, self.options.preview == Some(true));
        if self.options.disable_all_cops || self.options.enable_all_cops {
            set_all_enabled(&mut hash, !self.options.disable_all_cops);
        }
        hash
    }

    /// The topmost config's `AllCops/Exclude` also applies below it.
    pub(crate) fn add_parent_excludes(&mut self, layer: &mut Layer) -> Result<(), LoadError> {
        let root = self.project_root();
        let Some(top) = self.dotfiles(&layer.path, root.as_deref()).last() else {
            return Ok(());
        };
        if top == layer.path {
            return Ok(());
        }
        let top = self.load_file(&top, true)?;
        let excludes = top.hash.section("AllCops").and_then(|a| a.get("Exclude"));
        let Some(Value::List(excludes)) = excludes.cloned() else {
            return Ok(());
        };
        if layer.hash.section("AllCops").is_none() {
            layer.hash.insert("AllCops", Value::Map(Map::new()));
        }
        if let Some(Value::Map(all_cops)) = layer.hash.get_mut("AllCops") {
            let own = all_cops.get("Exclude").cloned().unwrap_or(Value::Null);
            all_cops.insert("Exclude", union(&own, &Value::List(excludes)));
        }
        Ok(())
    }
}

/// The one way to a config file's text.
pub(super) fn read(files: &ConfigFiles, path: &str) -> std::io::Result<Vec<u8>> {
    match files.get(path) {
        Some(text) => Ok(text.clone().into_bytes()),
        None => std::fs::read(path),
    }
}

/// Paths in a `.rubocop*` file are relative to it. In any other file, and in
/// the user's own `~/.rubocop.yml`, they are relative to the working directory.
pub(crate) fn base_dir(path: &str, env: &Env) -> String {
    let is_user_file = env.home().is_some_and(|home| path == join(home, DOTFILE));
    if basename(path).starts_with(".rubocop") && !is_user_file {
        dirname(path).into()
    } else {
        env.cwd.clone()
    }
}

fn absolute_excludes(hash: &mut Map, base: &str) -> Result<(), LoadError> {
    for (key, section) in hash.iter_mut() {
        let Value::Map(section) = section else {
            continue;
        };
        match section.get_mut("Exclude") {
            None | Some(Value::Null) => {}
            Some(Value::List(list)) => {
                for entry in list {
                    if let Value::Str(path) = entry
                        && !is_absolute(path)
                    {
                        *path = expand_from(path, base);
                    }
                }
            }
            Some(other) => {
                return invalid(format!(
                    "`Exclude` of {key} must be a list, but is {}.",
                    other.inspect()
                ));
            }
        }
    }
    Ok(())
}

/// Keeps an inherited `Include` pointing at the same files.
fn rebase_includes(section: &mut Map, base_path: &str, path: &str) {
    if !basename(base_path).starts_with(".rubocop") {
        return;
    }
    if let Some(Value::List(includes)) = section.get_mut("Include") {
        for include in includes {
            if let Value::Str(pattern) = include {
                *pattern = relative(&join(dirname(base_path), pattern), dirname(path));
            }
        }
    }
}

fn set_all_enabled(hash: &mut Map, enabled: bool) {
    for (_, section) in hash.iter_mut() {
        if let Value::Map(section) = section {
            section.insert("Enabled", Value::Bool(enabled));
        }
    }
}

/// A plugin adds to `AllCops` lists and sets other keys.
fn merge_all_cops(mut all_cops: Map, added: Option<&Map>, set: &mut Vec<String>) -> Map {
    for (key, value) in added.into_iter().flat_map(Map::iter) {
        let merged = match (all_cops.get(key), value) {
            (Some(old @ Value::List(_)), Value::List(_)) => union(old, value),
            _ if set.iter().any(|k| k == key) => continue,
            _ => value.clone(),
        };
        set.push(key.into());
        all_cops.insert(key, merged);
    }
    all_cops
}

/// Every cop that the gem's code defines.
fn gem_cops(gem: &InstalledGem) -> Vec<ruby_cops::RubyCop> {
    ruby_cops::scan_gem(&gem.dir, &[])
}

fn info_in(gem: &InstalledGem, corrects: Option<bool>) -> CopInfo {
    CopInfo {
        corrects,
        min_ruby: None,
        max_ruby: None,
        origin: Some(gem.dir.clone()),
    }
}

/// Gives `key` the value that it has in `from`, which may be none.
fn restore(map: &mut Map, from: &Map, key: &str) {
    match from.get(key) {
        Some(value) => map.insert(key, value.clone()),
        None => map.remove(key),
    };
}

fn merge_plugin_config(defaults: &Map, plugin: Map) -> Map {
    let mut result = defaults.clone();
    for (key, value) in plugin {
        let merged = match (key.as_str(), result.get(&key), value) {
            ("AllCops", Some(Value::Map(old)), Value::Map(new)) => {
                let mut all_cops = old.clone();
                for (key, value) in new {
                    all_cops.insert(key, value);
                }
                Value::Map(all_cops)
            }
            // Most are the defaults that the plugin's config was merged with.
            (_, Some(Value::Map(old)), Value::Map(new))
                if old.shares_with(&new) && !has_inherit_mode(old) =>
            {
                continue;
            }
            (_, Some(Value::Map(old)), Value::Map(new)) => {
                Value::Map(merge(old, &new, MergeOptions::default()))
            }
            (_, _, value) => value,
        };
        result.insert(key, merged);
    }
    result
}

/// At any level. With it, merging equal lists may change them.
fn has_inherit_mode(map: &Map) -> bool {
    let inside = |value: &Value| value.as_map().is_some_and(has_inherit_mode);
    map.iter()
        .any(|(key, value)| key == "inherit_mode" || inside(value))
}

/// The text if it has no ERB to evaluate. `<%%` is an escaped `<%`.
fn without_erb(text: &str) -> Option<String> {
    let literal = text.replace("<%%", "\0");
    (!literal.contains("<%")).then(|| literal.replace('\0', "<%"))
}

#[cfg(test)]
mod tests {
    use super::oldest_rubies;

    #[test]
    fn a_gem_can_have_a_cop_for_older_rubies() {
        let code =
            "require 'rubocop'\nRuboCop::Cop::Style::HashExcept.minimum_target_ruby_version(2.0)\n";
        assert_eq!(oldest_rubies(code), [("Style/HashExcept".into(), (2, 0))]);
    }
}
