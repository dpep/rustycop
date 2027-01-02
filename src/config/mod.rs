//! `.rubocop.yml`, read the way RuboCop reads it. Adapted from RuboCop; see
//! NOTICE.md.

mod compact;
mod discovery;
mod gems;
pub(crate) mod glob;
mod loader;
mod merge;
mod obsoletion;
mod origin;
pub(crate) mod paths;
mod regexp;
mod registry;
mod ruby_cops;
mod selection;
mod similar;
mod store;
mod target;
#[cfg(test)]
mod tests;
mod validate;
mod value;
pub(crate) mod yaml;

pub(crate) use discovery::{FindOptions, NotFound, find_files, listing, why_not_found};
pub(crate) use gems::{Gems, locked_gems, lockfile_path, wrong_ruby_for_rubocop};
pub(crate) use loader::{ConfigFiles, Extension, LoadError, LoadOptions, PluginConfig};
#[cfg(test)]
pub(crate) use origin::without_pointers;
pub(crate) use origin::{Origins, POINTER, Place, Setting};
pub(crate) use paths::{Env, join, relative};
pub(crate) use registry::{CopInfo, Registry, RubyVersion, department_of, ruby_version};
pub(crate) use ruby_cops::find as find_ruby_cop;
pub(crate) use selection::{CopMask, CopSet, Selection};
pub(crate) use similar::similar;
pub(crate) use store::ConfigStore;
pub(crate) use validate::SEVERITIES;

pub(crate) use regexp::regexp_to_s;

pub use regexp::RubyRegex;
pub(crate) use regexp::{GaveUp, Group, split_literal, take_gave_up};
pub use value::{Map, Value};

use crate::cop::Severity;
use glob::PathPattern;
use loader::Defaults;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, LazyLock, OnceLock};
use target::{Place as Around, TargetRuby};

/// Where a config that is in no file applies. Nothing needs to be there.
const PROJECT: &str = "/project";

#[derive(Debug)]
pub struct ConfigError(pub String);

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ConfigError {}

/// The settings for the files under one config file, defaults included.
#[derive(Debug)]
pub(crate) struct Config {
    hash: Map,
    path: String,
    base_dir: String,
    project_root: Option<String>,
    env: Env,
    defaults: Arc<Defaults>,
    target_ruby: TargetRuby,
    target_rails: OnceLock<f64>,
    lockfile: OnceLock<Option<gems::Lockfile>>,
    files: discovery::FileRules,
    /// See `Loader::parents`.
    parents: BTreeMap<String, Vec<String>>,
    load: LoadOptions,
}

impl Config {
    /// RuboCop's defaults with `yaml` on top, as if it were `.rubocop.yml` in
    /// the working directory. For tests of the engine and of cops.
    pub(crate) fn from_yaml(yaml: &str) -> Result<Arc<Self>, ConfigError> {
        store::from_yaml(yaml).map_err(|e| ConfigError(e.to_string()))
    }

    /// See [`CopConfig::from_sections`].
    fn of_sections(hash: Map, cop: &str) -> Self {
        static BARE: LazyLock<Arc<Defaults>> = LazyLock::new(|| {
            Arc::new(Defaults {
                hash: Map::new(),
                registry: Registry::core(),
                obsoletions: obsoletion::Obsoletions::core(),
                extensions: Vec::new(),
                opaque: false,
                sources: Vec::new(),
            })
        });
        let mut defaults = BARE.clone();
        if defaults.registry.index(cop).is_none() {
            Arc::make_mut(&mut defaults)
                .registry
                .add(cop, registry::CopInfo::default());
        }
        let env = Env {
            cwd: PROJECT.into(),
            ..Env::default()
        };
        let place = Around {
            env: &env,
            path: None,
            base_dir: PROJECT,
            project_root: None,
        };
        let target_ruby = target::configured_ruby(hash.section("AllCops"), &place)
            .unwrap_or_else(target::default_ruby);
        let list = |key: &str| {
            let list = hash.section("AllCops").and_then(|all| all.get(key));
            list.map(Value::to_list).unwrap_or_default()
        };
        let files = discovery::FileRules::new(list, |value| selection::compile(value, &env));
        Self {
            hash,
            path: format!("{PROJECT}/.rubocop.yml"),
            base_dir: PROJECT.into(),
            project_root: None,
            env,
            defaults,
            target_ruby,
            target_rails: OnceLock::new(),
            lockfile: OnceLock::new(),
            files: files.unwrap_or_default(),
            parents: BTreeMap::new(),
            load: LoadOptions::default(),
        }
    }

    /// The config of a project in `/project` with this `.rubocop.yml`. What would be
    /// a warning is an error.
    pub(crate) fn of_plugin(plugin: PluginConfig, yaml: &str) -> Result<Arc<Self>, LoadError> {
        let env = Env {
            cwd: PROJECT.into(),
            ..Env::default()
        };
        let options = LoadOptions {
            plugins: [plugin].into(),
            files: Arc::new([(format!("{PROJECT}/.rubocop.yml"), yaml.to_owned())].into()),
            ..LoadOptions::default()
        };
        let mut store = ConfigStore::new(env, options, None, false)?;
        match &*store.take_warnings() {
            [] => store.for_cwd(),
            warnings => Err(LoadError::Invalid(warnings.join("\n"))),
        }
    }

    pub(crate) fn registry(&self) -> &Registry {
        &self.defaults.registry
    }

    /// Plugins and required Ruby code.
    pub(crate) fn extensions(&self) -> &[Extension] {
        &self.defaults.extensions
    }

    /// The settings, defaults included.
    pub(crate) fn to_yaml(&self) -> String {
        yaml::emit(&self.hash)
    }

    pub(crate) fn path(&self) -> &str {
        &self.path
    }

    /// What relative paths in it are relative to.
    pub(crate) fn base_dir(&self) -> &str {
        &self.base_dir
    }

    /// The `AllCops/Exclude` pattern that keeps `path` from being found.
    fn excluding(&self, path: &str) -> Option<Value> {
        let position = self.files.exclude_position(path)?;
        let patterns = self.all_cops("Exclude")?.to_list();
        patterns.into_iter().nth(position)
    }

    /// `qualified_legacy_cop_name`, for a name without its department.
    pub(crate) fn legacy_cop_name(&self, base: &str) -> Option<&str> {
        self.defaults.obsoletions.legacy_name(base)
    }

    /// What became of a cop that RuboCop or a plugin once had.
    pub(crate) fn advice_on_old_name(&self, name: &str) -> Option<String> {
        let is_loaded = |gem: &str| self.extensions().iter().any(|e| e.name == gem);
        self.defaults.obsoletions.advice(name, &is_loaded)
    }

    /// Ruby code that only RuboCop can run may define cops we don't know of.
    pub(crate) fn may_have_unknown_cops(&self) -> bool {
        self.defaults.opaque
    }

    /// Whether config says `Enabled: true` for the cop itself.
    pub(crate) fn is_switched_on(&self, name: &str) -> bool {
        self.section(name)
            .and_then(|options| options.get("Enabled"))
            == Some(&Value::Bool(true))
    }

    /// The raw section, without its department's settings.
    pub(crate) fn section(&self, name: &str) -> Option<&Map> {
        self.hash.section(name)
    }

    /// All sections.
    pub(crate) fn settings(&self) -> &Map {
        &self.hash
    }

    /// The raw section of RuboCop's and its plugins' defaults.
    pub(crate) fn default_section(&self, name: &str) -> Option<&Map> {
        self.defaults.hash.section(name)
    }

    pub(crate) fn all_cops(&self, key: &str) -> Option<&Value> {
        self.hash.section("AllCops")?.get(key)
    }

    pub(crate) fn is_set(&self, key: &str) -> bool {
        self.all_cops(key).is_some_and(Value::is_truthy)
    }

    /// The target as `(3, 4)`.
    pub(crate) fn target_ruby(&self) -> RubyVersion {
        let text = format!("{:?}", self.target_ruby.version);
        registry::ruby_version(&text).unwrap_or((2, 7))
    }

    /// Fails for a parser engine that can't read the target version.
    pub(crate) fn check_parser_engine(&self) -> Result<(), LoadError> {
        let engine = self.all_cops("ParserEngine").map(Value::to_string);
        let engine = engine.unwrap_or_default();
        target::check_parser_engine(&engine, &self.target_ruby).map_err(LoadError::Invalid)
    }

    pub(crate) fn target_rails(&self) -> f64 {
        *self
            .target_rails
            .get_or_init(|| target::target_rails(self.hash.section("AllCops"), &self.around()))
    }

    fn around(&self) -> Around<'_> {
        Around {
            env: &self.env,
            path: Some(&self.path),
            base_dir: &self.base_dir,
            project_root: self.project_root.as_deref(),
        }
    }

    /// Whether the lockfile has this gem in a version like `>= 1.2`, as
    /// `requires_gem` asks. `None` for a requirement that isn't valid.
    pub(crate) fn locks_gem(&self, gem: &str, requirements: &[String]) -> Option<bool> {
        match self.locked(gem) {
            Some(version) => gems::satisfies(requirements, &version),
            None => Some(false),
        }
    }

    /// The gem's version in the lockfile of the project, which needn't be the one that
    /// RuboCop was started with.
    pub(crate) fn locked(&self, gem: &str) -> Option<gems::GemVersion> {
        let lockfile = self.lockfile.get_or_init(|| {
            let path = self.around().lockfile()?;
            gems::Lockfile::read(&path)
        });
        lockfile.as_ref()?.version(gem)
    }

    /// The same for the version of Rails that the config targets.
    pub(crate) fn targets_rails(&self, requirements: &[String]) -> Option<bool> {
        let version = gems::GemVersion::parse(&format!("{:?}", self.target_rails()))?;
        gems::satisfies(requirements, &version)
    }

    /// `Config#for_cop`: the cop's section with `Enabled` worked out.
    pub(crate) fn for_cop(&self, name: &str) -> Map {
        let mut options = self.hash.section(name).cloned().unwrap_or_default();
        options.insert("Enabled", self.enabled_setting(name));
        for old in self.defaults.obsoletions.old_names(name) {
            for (key, value) in self.hash.section(old).into_iter().flat_map(Map::iter) {
                options.insert(key, value.clone());
            }
        }
        options
    }

    /// `true`, `false`, `pending` or `preview`.
    fn enabled_setting(&self, name: &str) -> Value {
        let set = self.hash.section(name).and_then(|o| o.get("Enabled"));
        if set == Some(&Value::Bool(true)) || name == "Lint/Syntax" {
            return Value::Bool(true);
        }
        let enabled = match set {
            Some(value) => value.clone(),
            None => Value::Bool(!self.is_set("DisabledByDefault")),
        };
        if enabled.as_str() == Some("override_department") {
            return Value::Bool(true);
        }
        if department_of(name).is_some_and(|dept| merge::is_disabled(&self.hash, dept)) {
            return Value::Bool(false);
        }
        enabled
    }

    /// `Config#for_badge`: the cop's settings over its department's.
    pub(crate) fn options(&self, name: &str) -> Map {
        let cop = self.for_cop(name);
        let Some(department) = department_of(name).and_then(|d| self.hash.section(d)) else {
            return cop;
        };
        let mut merged = department.clone();
        for (key, value) in cop {
            let value = match (key.as_str(), department.get("Exclude")) {
                ("Exclude", Some(ours)) if ours.is_truthy() && value.is_truthy() => {
                    merge::union(ours, &value)
                }
                _ => value,
            };
            merged.insert(key, value);
        }
        merged
    }

    /// The severity a cop's offenses get when the cop doesn't say.
    pub(crate) fn default_severity(name: &str) -> Severity {
        match name {
            "Lint/Syntax" => Severity::Fatal,
            _ if department_of(name) == Some("Lint") => Severity::Warning,
            _ => Severity::Convention,
        }
    }

    /// The cop's `Severity` setting, which beats what the cop asks for.
    pub(crate) fn severity(&self, name: &str) -> Option<Severity> {
        parse_severity(&self.options(name).get("Severity")?.to_string())
    }

    /// Whether the cop's corrections are safe, or `None` if it has none.
    /// RuboCop asks the defaults, whatever the project's config says.
    pub(crate) fn correction_safety(&self, name: &str) -> Option<bool> {
        let info = self.registry().info(name)?;
        let in_source = || ruby_cops::find(info.origin.as_deref()?, name).map(|cop| cop.corrects);
        if info.corrects.or_else(in_source) != Some(true) {
            return None;
        }
        let options = self.defaults.hash.section(name);
        let on = |key| {
            options
                .and_then(|o| o.get(key))
                .is_none_or(Value::is_truthy)
        };
        Some(on("Safe") && on("SafeAutoCorrect"))
    }

    /// Extensions that suit a bundle with these gems.
    pub(crate) fn suggested_extensions(&self, gems: &[String]) -> Vec<String> {
        let setting = match self.all_cops("SuggestExtensions") {
            Some(Value::Bool(true)) => {
                let defaults = self.defaults.hash.section("AllCops");
                defaults.and_then(|all| all.get("SuggestExtensions"))
            }
            setting => setting,
        };
        let suits = |value: &Value| {
            let wanted = value.to_list();
            wanted.iter().any(|gem| gems.contains(&gem.to_string()))
        };
        let extensions = setting
            .and_then(Value::as_map)
            .into_iter()
            .flat_map(Map::iter);
        let suited = extensions.filter(|(_, gems)| suits(gems));
        suited.map(|(name, _)| name.to_string()).collect()
    }

    /// The config's path for messages.
    pub(crate) fn smart_path(&self) -> String {
        self.env.smart(&self.path)
    }

    /// Cops that are pending and not decided on.
    pub(crate) fn undecided_cops(&self) -> Vec<(&str, String)> {
        let is_undecided = |name: &str, options: &Map| {
            options.get("Enabled").and_then(Value::as_str) == Some("pending")
                && !department_of(name).is_some_and(|dept| merge::is_disabled(&self.hash, dept))
                && match self.new_cops_setting(name).as_str() {
                    "enable" | "disable" => false,
                    "" | "pending" => true,
                    version => !self.added_by(name, version),
                }
                && self.registry().index(name).is_some()
        };
        self.hash
            .iter()
            .filter_map(|(name, options)| Some((name, options.as_map()?)))
            .filter(|(name, options)| is_undecided(name, options))
            .map(|(name, options)| {
                let added = options.get("VersionAdded").filter(|v| v.is_truthy());
                (name, added.map_or("N/A".into(), Value::to_string))
            })
            .collect()
    }

    /// `NewCops` for a cop's department, or for all.
    fn new_cops_setting(&self, name: &str) -> String {
        department_of(name)
            .and_then(|dept| self.hash.section(dept)?.get("NewCops"))
            .filter(|value| value.is_truthy())
            .or_else(|| self.all_cops("NewCops"))
            .map(Value::to_string)
            .unwrap_or_default()
    }

    fn enables_new_cop(&self, name: &str) -> bool {
        match self.new_cops_setting(name).as_str() {
            "enable" => true,
            "" | "pending" | "disable" => false,
            version => self.added_by(name, version),
        }
    }

    /// Whether the cop existed in `version`.
    fn added_by(&self, name: &str, version: &str) -> bool {
        let added = self.hash.section(name).and_then(|o| o.get("VersionAdded"));
        let parse = |text: &str| {
            let numeric = text.starts_with(|c: char| c.is_ascii_digit());
            numeric.then(|| gems::GemVersion::parse(text)).flatten()
        };
        match (added.and_then(|a| parse(&a.to_string())), parse(version)) {
            (Some(added), Some(version)) => added <= version,
            _ => false,
        }
    }

    /// One cop's settings, as cops read them.
    pub(crate) fn cop(self: &Arc<Self>, name: &str) -> CopConfig {
        CopConfig {
            options: Arc::new(self.options(name)),
            config: self.clone(),
        }
    }
}

pub(crate) fn parse_severity(name: &str) -> Option<Severity> {
    Some(match name {
        "info" => Severity::Info,
        "refactor" => Severity::Refactor,
        "convention" => Severity::Convention,
        "warning" => Severity::Warning,
        "error" => Severity::Error,
        "fatal" => Severity::Fatal,
        _ => return None,
    })
}

/// One cop's options, with a way to read the others'.
#[derive(Clone, Debug)]
pub struct CopConfig {
    options: Arc<Map>,
    config: Arc<Config>,
}

impl CopConfig {
    /// A config made of `sections` and nothing else: cop names and `AllCops`,
    /// with their options. RuboCop's defaults are not added, and a target that
    /// `AllCops` doesn't give is RuboCop's own default. It is the config of a
    /// project in `/project`.
    pub fn from_sections(cop: &str, sections: Map) -> Self {
        Arc::new(Config::of_sections(sections, cop)).cop(cop)
    }

    /// All of them: RuboCop's `cop_config`.
    pub(crate) fn options(&self) -> &Map {
        &self.options
    }

    pub(crate) fn whole(&self) -> &Arc<Config> {
        &self.config
    }

    /// The option, from the cop's section or its department's.
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.options.get(key)
    }

    /// An option as a condition: Ruby's `if cop_config['AllowX']`.
    pub fn is_on(&self, option: &str) -> bool {
        self.get(option).is_some_and(Value::is_truthy)
    }

    /// The strings in an option that is a list.
    pub fn names(&self, option: &str) -> Vec<String> {
        let names = self.get(option).and_then(Value::as_list);
        let names = names.unwrap_or_default().iter();
        names.filter_map(Value::as_str).map(str::to_owned).collect()
    }

    /// An option that the Ruby compares with a number.
    ///
    /// # Errors
    /// If it isn't one, or is missing: the Ruby raises then.
    pub fn number(&self, option: &str) -> Result<f64, ConfigError> {
        match self.get(option) {
            Some(Value::Int(number)) => Ok(*number as f64),
            Some(Value::Float(number)) => Ok(*number),
            _ => Err(ConfigError(format!("{option} is not a number"))),
        }
    }

    /// The same for a limit on a count, without its fraction: `count > max` is as true
    /// without it, and `%d` prints none.
    ///
    /// # Errors
    /// Those of `number`.
    pub fn limit(&self, option: &str) -> Result<i64, ConfigError> {
        self.number(option).map(|limit| limit.floor() as i64)
    }

    /// The same for a count that has to reach it: `count >= min`.
    ///
    /// # Errors
    /// Those of `number`.
    pub fn minimum(&self, option: &str) -> Result<i64, ConfigError> {
        self.number(option).map(|minimum| minimum.ceil() as i64)
    }

    /// `limit` for `cop_config[option] || default`.
    ///
    /// # Errors
    /// Those of `number`, but for a missing option.
    pub fn limit_or(&self, option: &str, default: i64) -> Result<i64, ConfigError> {
        match self.is_on(option) {
            true => self.limit(option),
            false => Ok(default),
        }
    }

    pub fn for_cop(&self, name: &str) -> CopConfig {
        self.config.cop(name)
    }

    /// Whether `name` is switched on, as RuboCop's `config.cop_enabled?`. A
    /// pending cop counts.
    pub fn is_enabled(&self, name: &str) -> bool {
        self.config.enabled_setting(name).is_truthy()
    }

    /// An `AllCops` setting.
    pub fn all_cops(&self, key: &str) -> Option<&Value> {
        self.config.all_cops(key)
    }

    /// Every constant that RuboCop might have of the project's Ruby code. `None` if
    /// that can't be told, or if it loads another gem than these.
    pub fn loaded_constants(&self, gems: &[&str]) -> Option<BTreeSet<String>> {
        let mut names = BTreeSet::new();
        for extension in self.config.extensions() {
            let is_gem = extension.version.is_some();
            if !(is_gem && gems.contains(&&*extension.name)) {
                names.extend(extension.constants.iter().flatten().cloned());
                extension.constants.as_ref()?;
            }
        }
        Some(names)
    }

    /// A file's path for a message: relative to the working directory.
    pub fn smart_path(&self, path: &str) -> String {
        self.config.env.smart(path)
    }

    /// `file_to_exclude?`, for an absolute path. Such a file is linted if the command
    /// line names it.
    pub fn excludes_file(&self, path: &str) -> bool {
        self.config.excludes_file(path)
    }

    /// `allowed_camel_case_file?`, for an absolute path.
    pub fn allows_camel_case_file(&self, path: &str) -> bool {
        self.config.allows_camel_case_file(path)
    }

    /// What paths in config are relative to.
    pub(crate) fn project(&self) -> (&str, &Env) {
        (&self.config.base_dir, &self.config.env)
    }

    pub fn target_ruby(&self) -> (u8, u8) {
        self.config.target_ruby()
    }

    pub fn target_rails(&self) -> f64 {
        self.config.target_rails()
    }
}
