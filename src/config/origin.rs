//! Which file and line decides a setting. Files are read again for it, so that
//! a run that doesn't ask pays nothing.

use super::loader::{self, ConfigFiles};
use super::paths::Env;
use super::selection::{Selection, is_enabled};
use super::value::{Map, Value};
use super::yaml::{self, Lines};
use super::{Config, CopInfo, department_of};
use std::collections::BTreeMap;

const ALL: &str = "AllCops";

/// Where a setting is written.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Place {
    /// Absolute.
    pub(crate) path: String,
    pub(crate) line: u64,
}

/// A line to add to RuboCop's words for a problem: where it is, and what to do
/// if that isn't clear.
pub(crate) const POINTER: &str = "\n  --> ";

/// The text of a config file, which has been loaded before.
fn read(files: &ConfigFiles, path: &str) -> String {
    let bytes = loader::read(files, path).unwrap_or_default();
    String::from_utf8_lossy(&bytes).into_owned()
}

/// Where `file` or a file that it inherits from has a section, and the key in
/// it, as `POINTER` and the place. Empty if none has.
pub(super) fn pointer(
    files: &ConfigFiles,
    parents: &BTreeMap<String, Vec<String>>,
    env: &Env,
    file: &str,
    section: &str,
    key: &str,
) -> String {
    let base = |name: &str| name.rsplit('/').next().map(str::to_string);
    let sections = yaml::lines(&read(files, file)).keys;
    let found = sections.get(section).or_else(|| {
        // Config may leave out the department, or have a wrong one.
        let mut names = sections.iter();
        let same = names.find(|(name, _)| base(name) == base(section) && section.contains('/'));
        Some(same?.1)
    });
    let line = found.and_then(|lines| match key {
        "" => Some(lines.line),
        key => Some(lines.keys.get(key)?.line),
    });
    if let Some(line) = line {
        return format!("{POINTER}{}:{line}", env.smart(file));
    }
    let mut parents_of = parents.get(file).into_iter().flatten().rev();
    let found = parents_of.find_map(|parent| {
        let found = pointer(files, parents, env, parent, section, key);
        (!found.is_empty()).then_some(found)
    });
    found.unwrap_or_default()
}

/// RuboCop's words alone, for comparing them.
#[cfg(test)]
pub(crate) fn without_pointers(text: &str) -> String {
    let mark = &POINTER[1..];
    let is_ours =
        |line: &&str| line.starts_with(mark) || line.starts_with(&format!("stderr {mark}"));
    let lines = text.split('\n').filter(|line| !is_ours(line));
    lines.collect::<Vec<_>>().join("\n")
}

/// Whether a cop is on, and why.
#[derive(Debug, PartialEq)]
pub(crate) struct Decision {
    pub(crate) on: bool,
    /// Follows "On: " or "Off: ".
    pub(crate) why: String,
    pub(crate) at: Option<Place>,
}

/// A setting that the project, or a gem it uses, gives a cop.
#[derive(Debug, PartialEq)]
pub(crate) struct Setting {
    pub(crate) name: String,
    pub(crate) value: Value,
    pub(crate) default: Option<Value>,
    /// Several if their lists are merged, the one that counts most first.
    pub(crate) places: Vec<Place>,
    /// The gem whose defaults have it, if no file of the project's does.
    pub(crate) gem: Option<String>,
}

struct Layer {
    path: String,
    values: Map,
    lines: Lines,
}

impl Layer {
    /// `path` is a file's, or stands for one.
    fn new(config: &Config, path: &str, text: &str) -> Self {
        let values = match yaml::parse(text).map(|document| document.root) {
            Ok(Value::Map(values)) => values,
            _ => Map::new(),
        };
        let mut lines = yaml::lines(text);
        // Under their full names, as the loader has them.
        let qualified = |name: &str| {
            let name = name.to_string();
            if config.defaults.obsoletions.names_cop(&name) {
                return name;
            }
            let full = config.registry().qualify(&name, "", true);
            full.map_or(name, |full| full.name)
        };
        let keys = std::mem::take(&mut lines.keys).into_iter();
        lines.keys = keys.map(|(name, line)| (qualified(&name), line)).collect();
        let values = values.into_iter().map(|(name, v)| (qualified(&name), v));
        Self {
            path: path.into(),
            values: values.collect(),
            lines,
        }
    }

    fn read(config: &Config, path: &str) -> Self {
        Self::new(config, path, &read(&config.load.files, path))
    }

    fn get(&self, section: &str, key: &str) -> Option<&Value> {
        self.values.section(section)?.get(key)
    }

    fn place(&self, section: &str, key: &str) -> Option<Place> {
        let section = self.lines.keys.get(section)?;
        let line = section.keys.get(key).unwrap_or(section).line;
        Some(Place {
            path: self.path.clone(),
            line,
        })
    }
}

/// The files behind a config.
pub(crate) struct Origins<'a> {
    config: &'a Config,
    /// The project's, and what they inherit. The first that has a key wins.
    files: Vec<Layer>,
    /// The defaults of gems, the last one first.
    gems: Vec<(String, Layer)>,
}

impl<'a> Origins<'a> {
    pub(crate) fn of(config: &'a Config) -> Self {
        let mut files = Vec::new();
        if std::path::Path::new(config.path()).is_absolute() {
            add_with_parents(config, config.path(), &mut files);
        }
        let gems = config.defaults.sources.iter().rev();
        let gems = gems.filter_map(|(name, path)| {
            let layer = Layer::read(config, path.as_deref()?);
            Some((name.clone(), layer))
        });
        Self {
            config,
            files,
            gems: gems.collect(),
        }
    }

    fn place(&self, section: &str, key: &str) -> Option<Place> {
        let has = |layer: &&Layer| layer.get(section, key).is_some();
        self.files.iter().find(has)?.place(section, key)
    }

    /// Where a file of the project's has `value`, or an item of the list there.
    /// Otherwise the gem whose default it is, if it isn't RuboCop's.
    pub(crate) fn item(
        &self,
        section: &str,
        key: &str,
        value: &Value,
    ) -> Result<Place, Option<&str>> {
        let mut names = vec![section];
        names.extend(self.config.defaults.obsoletions.old_names(section));
        names.extend(department_of(section));
        let of = |layer: &Layer| {
            names.iter().find_map(|name| {
                let set = layer.get(name, key)?;
                let at = layer.place(name, key)?;
                if set == value {
                    return Some(at);
                }
                let written = set
                    .to_list()
                    .into_iter()
                    .find(|item| is_from(value, item))?;
                let written = match &written {
                    Value::Str(text) => text.clone(),
                    other => other.inspect(),
                };
                let text = read(&self.config.load.files, &layer.path);
                let mut lines = text.lines().skip(at.line.saturating_sub(1) as usize);
                let below = lines.position(|line| line.contains(&written));
                let line = at.line + below.unwrap_or(0) as u64;
                Some(Place { line, ..at })
            })
        };
        if let Some(place) = self.files.iter().find_map(of) {
            return Ok(place);
        }
        let gem = self.gems.iter().find(|(_, layer)| {
            let set = names.iter().find_map(|name| layer.get(name, key));
            set.is_some_and(|set| set == value || set.to_list().iter().any(|i| is_from(value, i)))
        });
        Err(gem.map(|(name, _)| name.as_str()))
    }

    /// Where the main config file has the cop's section.
    pub(crate) fn section(&self, cop: &str) -> Option<Place> {
        let main = self.files.first().filter(|_| self.has_file())?;
        let line = main.lines.keys.get(cop)?.line;
        Some(Place {
            path: main.path.clone(),
            line,
        })
    }

    pub(crate) fn has_file(&self) -> bool {
        !self.files.is_empty()
    }

    /// What decides whether the cop runs. Follows `Config::enabled_setting`
    /// and the loader's rules for departments and `DisabledByDefault`.
    pub(crate) fn decision(&self, cop: &str, selection: &Selection) -> Decision {
        let config = self.config;
        let on = is_enabled(config, selection, cop);
        let (why, at) = self.reason(cop, on, selection);
        Decision { on, why, at }
    }

    fn reason(&self, cop: &str, on: bool, selection: &Selection) -> (String, Option<Place>) {
        if cop == "Lint/Syntax" {
            return ("it can't be switched off".into(), None);
        }
        let config = self.config;
        let state = config.enabled_setting(cop);
        match state.as_str() {
            Some("pending") => return self.reason_for_new(cop, on, selection),
            Some("preview") => {
                let why = "it is a preview, which `AllCops/Preview` or --preview switches on";
                return (why.into(), self.place(ALL, "Preview"));
            }
            _ => {}
        }
        let mut names = vec![cop];
        names.extend(config.defaults.obsoletions.old_names(cop));
        let department = department_of(cop).unwrap_or_default();
        // A department that is switched on hides that an inherited file had it off.
        let mut on_again = None;
        for layer in &self.files {
            for name in &names {
                if let Some(set) = layer.get(name, "Enabled").filter(|v| **v != Value::Null) {
                    return (format!("`Enabled: {set}`"), layer.place(name, "Enabled"));
                }
            }
            let department_is = layer.get(department, "Enabled").and_then(Value::as_bool);
            if department_is == Some(true) && on_again.is_none() {
                on_again = layer.place(department, "Enabled");
            }
            if department_is == Some(false) {
                if on_again.is_some() {
                    let why = format!("its department is on, with `{department}: Enabled: true`");
                    return (why, on_again);
                }
                let why = format!("its department is off, with `{department}: Enabled: false`");
                return (why, layer.place(department, "Enabled"));
            }
        }

        let options = &config.load;
        let by_option = options.enable_all_cops || options.disable_all_cops;
        let all = |key: &str| !by_option && config.is_set(key);
        if options.disable_all_cops || all("DisabledByDefault") {
            let named = self
                .files
                .iter()
                .find(|layer| layer.values.section(cop).is_some());
            let (what, at) = if by_option {
                ("--disable-all-cops".to_string(), None)
            } else {
                (
                    "`AllCops: DisabledByDefault: true`".to_string(),
                    self.place(ALL, "DisabledByDefault"),
                )
            };
            return match named {
                Some(layer) => (
                    format!("{what} leaves on what config names"),
                    layer.place(cop, ""),
                ),
                None if on => (
                    format!("its department is on, with `{department}: Enabled: true`"),
                    self.place(department, "Enabled"),
                ),
                None => (what, at),
            };
        }
        if options.enable_all_cops {
            return ("--enable-all-cops".into(), None);
        }
        if all("EnabledByDefault") {
            return (
                "`AllCops: EnabledByDefault: true`".into(),
                self.place(ALL, "EnabledByDefault"),
            );
        }
        let defaults = config.defaults.hash.section(cop);
        let preview = defaults.and_then(|options| options.section("Preview"));
        if selection.previews(config) && preview.is_some_and(|p| p.contains_key("Enabled")) {
            let why = "RuboCop's default in preview, which `AllCops/Preview` or --preview asks for";
            return (why.into(), self.place(ALL, "Preview"));
        }
        let gem = self.gems.iter().find(|(_, layer)| {
            layer.get(cop, "Enabled").is_some() || layer.get(department, "Enabled").is_some()
        });
        match gem {
            Some((gem, _)) => (format!("the default of {gem}"), None),
            None => ("RuboCop's default".into(), None),
        }
    }

    /// For a cop that is pending until someone decides.
    fn reason_for_new(
        &self,
        cop: &str,
        on: bool,
        selection: &Selection,
    ) -> (String, Option<Place>) {
        let config = self.config;
        if selection.enable_pending || selection.disable_pending {
            let option = if on { "enable" } else { "disable" };
            return (format!("new, and --{option}-pending-cops"), None);
        }
        let added = config.for_cop(cop).get("VersionAdded").cloned();
        let added = added.filter(Value::is_truthy);
        let since = added.map_or(String::new(), |version| format!(" in {version}"));
        let setting = config.new_cops_setting(cop);
        let department = department_of(cop).unwrap_or_default();
        for section in [department, ALL] {
            if let Some(at) = self.place(section, "NewCops")
                && setting != "pending"
            {
                let why = format!("new{since}, and `{section}: NewCops: {setting}`");
                return (why, Some(at));
            }
        }
        let why = format!("new{since}, so config has to decide: `Enabled`, or `AllCops: NewCops`");
        (why, None)
    }

    /// What differs from the defaults of RuboCop, or was written down although
    /// it doesn't.
    pub(crate) fn settings(&self, cop: &str) -> Vec<Setting> {
        let config = self.config;
        let options = config.options(cop);
        let defaults = yaml::parse(super::loader::DEFAULT_YML);
        let defaults = defaults.map_or(Value::Null, |document| document.root);
        let default = |key: &str| defaults.as_map()?.section(cop)?.get(key).cloned();
        let mut names = vec![cop];
        names.extend(config.defaults.obsoletions.old_names(cop));
        names.extend(department_of(cop));

        let mut settings = Vec::new();
        for (key, value) in options.iter() {
            let is_about_the_cop = [
                "Enabled",
                "inherit_mode",
                "NewCops",
                "StyleGuideBaseURL",
                "DocumentationBaseURL",
                "DocumentationExtension",
            ];
            if is_about_the_cop.contains(&key) {
                continue;
            }
            let mut setters = Vec::new();
            for layer in &self.files {
                for name in &names {
                    if let Some(set) = layer.get(name, key) {
                        setters.push((set, layer.place(name, key)));
                    }
                }
            }
            let is_merged = setters.first().is_some_and(|(set, _)| {
                let count = |value: &Value| value.as_list().map_or(0, <[Value]>::len);
                count(value) > count(set)
            });
            if !is_merged {
                setters.truncate(1);
            }
            let places: Vec<Place> = setters.into_iter().filter_map(|(_, at)| at).collect();
            let gem = self
                .gems
                .iter()
                .find(|(_, layer)| layer.get(cop, key).is_some());
            let is_own = config
                .registry()
                .info(cop)
                .is_some_and(|info| info.origin.is_some());
            let gem = gem.filter(|_| places.is_empty() && !is_own);
            if places.is_empty() && gem.is_none() {
                continue;
            }
            let default = match is_own {
                true => self
                    .gems
                    .iter()
                    .find_map(|(_, layer)| layer.get(cop, key).cloned()),
                false => default(key),
            };
            settings.push(Setting {
                name: key.into(),
                value: value.clone(),
                default,
                places,
                gem: gem.map(|(name, _)| name.clone()),
            });
        }
        settings
    }

    /// Why the cop doesn't run with the target Ruby, if so.
    pub(crate) fn wrong_ruby(&self, cop: &str) -> Option<String> {
        let CopInfo {
            min_ruby, max_ruby, ..
        } = self.config.registry().info(cop)?;
        let target = self.config.target_ruby();
        let needs = match (min_ruby, max_ruby) {
            (Some((major, minor)), _) if target < (*major, *minor) => {
                format!("Ruby {major}.{minor} or later")
            }
            (_, Some((major, minor))) if target > (*major, *minor) => {
                format!("Ruby {major}.{minor} or earlier")
            }
            _ => return None,
        };
        let source = match self.config.target_ruby.source.as_str() {
            "default" => "RuboCop's default, as nothing here says which",
            source => source,
        };
        let (major, minor) = target;
        Some(format!(
            "it is for {needs}, and this project targets {major}.{minor}, from {source}"
        ))
    }
}

/// Whether a pattern is this one. The loader makes those of `Exclude` absolute.
fn is_from(pattern: &Value, written: &Value) -> bool {
    match (pattern, written) {
        (Value::Str(pattern), Value::Str(written)) => pattern
            .strip_suffix(written.trim_start_matches("./"))
            .is_some_and(|dir| dir.is_empty() || dir.ends_with('/')),
        _ => pattern == written,
    }
}

/// The file, then what it inherits. Of several parents the last one wins.
fn add_with_parents(config: &Config, path: &str, files: &mut Vec<Layer>) {
    files.push(Layer::read(config, path));
    for parent in config.parents.get(path).into_iter().flatten().rev() {
        // A file that inherits itself wouldn't have loaded.
        add_with_parents(config, parent, files);
    }
}
