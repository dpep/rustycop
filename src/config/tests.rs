//! Compares resolved config with what RuboCop recorded: see
//! `tests/config/record.rb`, which defines the format.

use super::paths::{Env, join};
use super::value::{Map, Value};
use super::*;
use crate::source::NO_FILE;
use crate::versions::gem_cops;
use std::collections::BTreeMap;
use std::fmt::Write;
use std::path::Path;

const SCENARIOS: &str = include_str!("../../tests/config/scenarios.yml");
const EXPECTED: &str = include_str!("../../tests/config/expected.txt");

struct Project {
    root: String,
    env: Env,
    /// Config that isn't on disk like this.
    files: Arc<BTreeMap<String, String>>,
}

impl Project {
    fn new(name: &str, scenario: &Map) -> Self {
        let root = Path::new("/tmp")
            .join(format!("rustycop-{}-{name}", std::process::id()))
            .join("project");
        std::fs::create_dir_all(&root).unwrap();
        let root = std::fs::canonicalize(root).unwrap();
        let root = root.to_str().unwrap().to_string();
        for (path, text) in scenario.section("files").into_iter().flat_map(Map::iter) {
            let path = join(&root, path);
            std::fs::create_dir_all(Path::new(&path).parent().unwrap()).unwrap();
            std::fs::write(&path, text.to_string()).unwrap();
        }
        let cwd = match scenario.get("cwd") {
            Some(cwd) => join(&root, &cwd.to_string()),
            None => root.clone(),
        };
        std::fs::create_dir_all(&cwd).unwrap();
        let gems = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/config/gems");
        let mut vars = vec![
            ("HOME".to_string(), join(&root, "home")),
            ("GEM_HOME".to_string(), gems.to_string()),
        ];
        for (key, value) in scenario.section("env").into_iter().flat_map(Map::iter) {
            vars.push((key.into(), value.to_string().replace('@', &root)));
        }
        let env = Env {
            cwd,
            vars: vars.into_iter().collect(),
        };
        Self {
            root,
            env,
            files: Arc::default(),
        }
    }

    fn keep_config_in_memory(&mut self, scenario: &Map) {
        let files = scenario.section("files").into_iter().flat_map(Map::iter);
        let config = files.filter(|(path, _)| path.ends_with(".yml"));
        let config = config.map(|(path, text)| (join(&self.root, path), text.to_string()));
        self.files = Arc::new(config.collect());
        for path in self.files.keys() {
            std::fs::remove_file(path).unwrap();
        }
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        if let Some(parent) = Path::new(&self.root).parent() {
            let _ = std::fs::remove_dir_all(parent);
        }
    }
}

fn strings(value: Option<&Value>) -> Vec<String> {
    value
        .map(Value::to_list)
        .unwrap_or_default()
        .iter()
        .map(Value::to_string)
        .collect()
}

/// In the format of `expected.txt`, with pointers.
fn report(scenario: &Map, project: &Project) -> String {
    let options = scenario.section("options").cloned().unwrap_or_default();
    let on = |key| options.get(key) == Some(&Value::Bool(true));
    let load = LoadOptions {
        enable_all_cops: on("enable_all_cops"),
        disable_all_cops: on("disable_all_cops"),
        ignore_parent_exclusion: on("ignore_parent_exclusion"),
        ignore_unrecognized_cops: on("ignore_unrecognized_cops"),
        preview: options.get("preview").and_then(Value::as_bool),
        files: project.files.clone(),
        ..LoadOptions::default()
    };
    let selection = Selection {
        only: options.get("only").map(|only| strings(Some(only))),
        except: strings(options.get("except")),
        safe: on("safe"),
        only_guide_cops: on("only_guide_cops"),
        enable_pending: on("enable_pending_cops"),
        disable_pending: on("disable_pending_cops"),
        preview: load.preview,
    };
    let config = scenario.get("config").map(Value::to_string);
    let mut out = String::new();
    let mut warnings = Vec::new();
    let mut run = || -> Result<(), LoadError> {
        let force_default = on("force_default_config");
        let store = ConfigStore::new(
            project.env.clone(),
            load.clone(),
            config.as_deref(),
            force_default,
        );
        let mut store = store?;
        let mut seen: Vec<Arc<Config>> = Vec::new();
        for file in strings(scenario.get("show")) {
            let path = join(&project.root, &file);
            let config = store.for_file(&path)?;
            writeln!(out, "file {file}\nconfig {}", config.path()).unwrap();
            if !seen.iter().any(|old| Arc::ptr_eq(old, &config)) {
                describe_settings(&config, &mut out);
            }
            describe_cops(&config, &selection, &path, &mut out)?;
            seen.push(config);
        }
        warnings = store.take_warnings();
        Ok(())
    };
    if let Err(e) = run() {
        let e = e.to_string();
        let message = super::origin::without_pointers(&e);
        writeln!(out, "error {}", message.replace('\n', "\\n")).unwrap();
        for line in e.lines().filter(|line| line.starts_with(&POINTER[1..])) {
            writeln!(out, "{line}").unwrap();
        }
    }
    for line in warnings.iter().flat_map(|w| w.lines()) {
        writeln!(out, "stderr {line}").unwrap();
    }
    out.replace(&project.root, "@")
}

fn sorted_names(config: &Config) -> Vec<&str> {
    let mut names: Vec<&str> = config.registry().names().collect();
    names.sort_unstable();
    names
}

fn describe_settings(config: &Config, out: &mut String) {
    let defaults = &config.defaults.hash;
    let ruby = config.target_ruby.version;
    writeln!(out, "ruby {ruby:?} rails {:?}", config.target_rails()).unwrap();
    for (key, value) in config.section("AllCops").unwrap().iter() {
        if defaults.section("AllCops").unwrap().get(key) != Some(value) {
            writeln!(out, "AllCops/{key} {}", value.inspect()).unwrap();
        }
    }
    let empty = Map::new();
    for name in sorted_names(config) {
        let mine = config.options(name);
        let base = defaults.section(name).unwrap_or(&empty);
        let mut changed: Vec<_> = mine
            .iter()
            .filter(|(k, v)| base.get(k) != Some(v))
            .collect();
        changed.sort_by_key(|(key, _)| *key);
        let changed: Map = changed.into_iter().map(|(k, v)| (k, v.clone())).collect();
        let mut gone: Vec<&str> = base
            .keys()
            .filter(|key| *key != "Preview" && !mine.contains_key(key))
            .collect();
        gone.sort_unstable();
        if changed.is_empty() && gone.is_empty() {
            continue;
        }
        write!(out, "cop {name} {}", Value::Map(changed).inspect()).unwrap();
        if !gone.is_empty() {
            write!(out, " without {gone:?}").unwrap();
        }
        out.push('\n');
    }
}

fn describe_cops(
    config: &Arc<Config>,
    selection: &Selection,
    path: &str,
    out: &mut String,
) -> Result<(), LoadError> {
    let defaults = &config.defaults.hash;
    let names = sorted_names(config);
    let set = CopSet::new(config.clone(), selection)?;
    let usual = |name: &str| {
        defaults.section(name).and_then(|o| o.get("Enabled")) == Some(&Value::Bool(true))
    };
    let runs = set.for_file(path, &[]);
    let runs: Vec<&str> = set.names(&runs).collect();
    let list = |keep: &dyn Fn(&str) -> bool| {
        let kept: Vec<&str> = names.iter().copied().filter(|name| keep(name)).collect();
        kept.join(" ")
    };
    let on = list(&|name| set.is_enabled(name) && !usual(name));
    let off = list(&|name| !set.is_enabled(name) && usual(name));
    let skips = list(&|name| set.is_enabled(name) && !runs.contains(&name));
    writeln!(out, "on {on}\noff {off}\nskips {skips}").unwrap();
    Ok(())
}

/// The first few lines that differ, which is more use than two long texts.
fn difference(ours: &str, rubocops: &str) -> Option<String> {
    let clean = |text: &str| {
        text.lines()
            .map(|l| l.trim_end().to_string())
            .collect::<Vec<_>>()
    };
    let (ours, rubocops) = (clean(ours), clean(rubocops));
    if ours == rubocops {
        return None;
    }
    let mut out = String::new();
    let only = |a: &[String], b: &[String], sign: char, out: &mut String| {
        for line in a.iter().filter(|line| !b.contains(line)).take(6) {
            let short: String = line.chars().take(600).collect();
            writeln!(out, "  {sign} {short}").unwrap();
        }
    };
    only(&rubocops, &ours, '-', &mut out);
    only(&ours, &rubocops, '+', &mut out);
    if out.is_empty() {
        out.push_str("  same lines in another order\n");
    }
    Some(out)
}

/// Whatever still looked at the disk would find nothing.
#[test]
fn config_in_memory_counts_instead_of_the_disk() {
    let Value::Map(scenarios) = yaml::parse(SCENARIOS).unwrap().root else {
        panic!("not a map");
    };
    let all = |scenario: &Map, project: &Project| {
        let mut out = report(scenario, project);
        let load = LoadOptions {
            files: project.files.clone(),
            ..LoadOptions::default()
        };
        let store = ConfigStore::new(project.env.clone(), load, None, false);
        let Ok(config) = store.and_then(|mut store| store.for_cwd()) else {
            return out;
        };
        let origins = Origins::of(&config);
        let is_set = |cop: &&str| config.section(cop) != config.default_section(cop);
        for cop in config.registry().names().filter(is_set) {
            let reason = origins.decision(cop, &Selection::default());
            writeln!(out, "{cop} {reason:?}").unwrap();
        }
        out.replace(&project.root, "@")
    };
    for (name, scenario) in scenarios.iter() {
        let scenario = scenario.as_map().unwrap();
        let mut project = Project::new(&format!("memory-{name}"), scenario);
        let expected = all(scenario, &project);
        project.keep_config_in_memory(scenario);
        let ours = all(scenario, &project);
        if let Some(difference) = difference(&ours, &expected) {
            panic!("- on disk, + in memory\n{name}\n{difference}");
        }
    }
}

#[test]
fn scenarios_resolve_as_in_rubocop() {
    let Value::Map(scenarios) = yaml::parse(SCENARIOS).unwrap().root else {
        panic!("not a map");
    };
    let mut expected = Map::new();
    for block in EXPECTED.split("== ").skip(1) {
        let (name, body) = block.split_once('\n').unwrap();
        expected.insert(name, Value::Str(body.into()));
    }
    assert_eq!(
        expected.len(),
        scenarios.len(),
        "record the scenarios again"
    );
    let mut failures = String::new();
    for (name, scenario) in scenarios.iter() {
        let scenario = scenario.as_map().unwrap();
        let project = Project::new(name, scenario);
        let ours = without_pointers(&report(scenario, &project));
        let rubocops = expected.get(name).and_then(Value::as_str).unwrap();
        if let Some(difference) = difference(&ours, rubocops) {
            writeln!(failures, "{name}\n{difference}").unwrap();
        }
    }
    assert!(failures.is_empty(), "- RuboCop, + ours\n{failures}");
}

/// The reason that `--explain` gives can't say the opposite of what happens.
#[test]
fn reasons_agree_with_what_runs() {
    let Value::Map(scenarios) = yaml::parse(SCENARIOS).unwrap().root else {
        panic!("not a map");
    };
    let (mut checked, mut wrong) = (0, String::new());
    for (name, scenario) in scenarios.iter() {
        let scenario = scenario.as_map().unwrap();
        let project = Project::new(&format!("reasons-{name}"), scenario);
        let config = scenario.get("config").map(Value::to_string);
        let store = ConfigStore::new(
            project.env.clone(),
            LoadOptions::default(),
            config.as_deref(),
            false,
        );
        let Ok(config) = store.and_then(|mut store| store.for_cwd()) else {
            continue;
        };
        let origins = Origins::of(&config);
        for cop in config.registry().names() {
            let decision = origins.decision(cop, &Selection::default());
            let says = |words: &[&str]| words.iter().any(|word| decision.why.contains(word));
            let defaults = config.defaults.hash.section(cop);
            let default = defaults.and_then(|options| options.get("Enabled"));
            let on = if says(&["is on", "leaves on", "EnabledByDefault", "can't"]) {
                true
            } else if says(&["is off", "DisabledByDefault", "decide", "NewCops: disable"]) {
                false
            } else if says(&["`Enabled: true`", "NewCops: enable"]) {
                true
            } else if says(&["`Enabled: false`"]) {
                false
            } else if says(&["in preview"]) {
                let preview = defaults.and_then(|options| options.section("Preview"));
                preview.and_then(|p| p.get("Enabled")) == Some(&Value::Bool(true))
            } else if says(&["default"]) {
                default.is_none_or(|default| *default == Value::Bool(true))
            } else {
                continue;
            };
            checked += 1;
            if on != decision.on {
                writeln!(wrong, "{name}: {cop}: {decision:?}").unwrap();
            }
        }
    }
    assert!(wrong.is_empty(), "{}", &wrong[..wrong.len().min(2000)]);
    assert!(checked > 10_000, "{checked}");
}

/// Checks a whole project, for comparisons the repository can't hold:
///
///     bundle exec ruby tests/config/record.rb project DIR FILE... > RECORDING
///     RUSTYCOP_PROJECT=DIR RUSTYCOP_RECORDING=RECORDING cargo test project_ -- --ignored
#[test]
#[ignore = "needs a project and RuboCop's recording of it"]
fn project_resolves_as_in_rubocop() {
    let root = std::fs::canonicalize(std::env::var("RUSTYCOP_PROJECT").unwrap()).unwrap();
    let root = root.to_str().unwrap().to_string();
    let recording = std::fs::read_to_string(std::env::var("RUSTYCOP_RECORDING").unwrap()).unwrap();
    let files = recording
        .lines()
        .filter_map(|line| line.strip_prefix("file "));
    let files = files.map(|file| Value::Str(file.into())).collect();
    let mut scenario = Map::new();
    scenario.insert("show", Value::List(files));
    let mut env = Env::current().unwrap();
    env.cwd = root.clone();
    let project = Project {
        root,
        env,
        files: Arc::default(),
    };
    let ours = without_pointers(&report(&scenario, &project));
    std::mem::forget(project);
    if let Some(difference) = difference(&ours, &recording) {
        panic!("- RuboCop, + ours\n{difference}");
    }
}

#[test]
fn files_are_found_as_in_rubocop() {
    let load = |text| match yaml::parse(text).unwrap().root {
        Value::Map(map) => map,
        _ => panic!("not a map"),
    };
    let scenarios = load(include_str!("../../tests/config/discovery.yml"));
    let expected = load(include_str!("../../tests/config/discovery.expected.yml"));
    let mut failures = String::new();
    for (name, scenario) in scenarios.iter() {
        let scenario = scenario.as_map().unwrap();
        let project = Project::new(&format!("find-{name}"), scenario);
        for (link, target) in scenario.section("links").into_iter().flat_map(Map::iter) {
            std::os::unix::fs::symlink(target.to_string(), join(&project.root, link)).unwrap();
        }
        let mut closed = strings(scenario.get("closed"));
        closed.sort_unstable();
        // SAFETY: a system call that takes nothing and can't fail.
        if !closed.is_empty() && unsafe { libc::geteuid() } == 0 {
            // Root can read them.
            continue;
        }
        let set_mode = |dir: &String, mode| {
            let mode = std::os::unix::fs::PermissionsExt::from_mode(mode);
            std::fs::set_permissions(join(&project.root, dir), mode).unwrap();
        };
        closed.iter().for_each(|dir| set_mode(dir, 0));
        let runs = scenario.get("runs").unwrap().to_list();
        let recorded = expected.get(name).unwrap().to_list();
        for (args, expected) in runs.iter().zip(recorded) {
            let (flags, paths): (Vec<String>, Vec<String>) = strings(Some(args))
                .into_iter()
                .partition(|arg| arg.starts_with("--"));
            let has = |flag: &str| flags.iter().any(|given| given == flag);
            let load = LoadOptions {
                ignore_parent_exclusion: has("--ignore-parent-exclusion"),
                ..LoadOptions::default()
            };
            let options = FindOptions {
                force_exclusion: has("--force-exclusion"),
                only_recognized: has("--only-recognized-file-types"),
                newest_first: false,
                stdin: false,
            };
            let mut store = ConfigStore::new(project.env.clone(), load, None, false).unwrap();
            let found = find_files(&mut store, &paths, &options).unwrap();
            let prefix = format!("{}/", project.root);
            let found: Vec<&str> = found
                .iter()
                .map(|f| f.strip_prefix(&prefix).unwrap())
                .collect();
            let expected = strings(Some(&expected));
            if found != expected[1..] {
                writeln!(
                    failures,
                    "{name} {args:?}\n  - {:?}\n  + {found:?}",
                    &expected[1..]
                )
                .unwrap();
            }
        }
        // To be able to delete them.
        closed.iter().for_each(|dir| set_mode(dir, 0o700));
    }
    assert!(failures.is_empty(), "- RuboCop, + ours\n{failures}");
}

#[test]
fn ready_made_sections_get_no_defaults() {
    let options = |pairs: &[(&str, Value)]| Value::Map(pairs.iter().cloned().collect());
    let sections = [
        ("Layout/LineLength", options(&[("Max", Value::Int(80))])),
        (
            "AllCops",
            options(&[("TargetRubyVersion", Value::Float(3.3))]),
        ),
    ];
    let config = CopConfig::from_sections("Layout/LineLength", sections.into_iter().collect());
    assert_eq!(config.get("Max"), Some(&Value::Int(80)));
    assert_eq!(config.get("AllowURI"), None);
    assert_eq!(config.target_ruby(), (3, 3));
    assert_eq!(config.for_cop("Style/Next").get("MinBodyLength"), None);
    let bare = CopConfig::from_sections("Style/Next", Map::new());
    assert_eq!(bare.target_ruby(), (2, 7));
}

/// A cop that applies to other versions of Ruby, or of Rails, than RuboCop's would be
/// skipped, or run, where it shouldn't.
#[test]
fn built_in_cops_are_for_the_versions_that_rubocops_are_for() {
    let registry = Registry::core();
    for cop in crate::cops::all() {
        let core = registry.info(&cop.name);
        let core = core.map(|info| (info.min_ruby, info.max_ruby, ""));
        let of_gem = || gem_cops().find(|of_gem| of_gem.name == &*cop.name);
        let recorded = core.or_else(|| of_gem().map(|it| (it.min_ruby, it.max_ruby, it.needs)));
        // `CopDef` has no way yet to ask for a gem.
        let ours = (cop.meta.min_ruby, cop.meta.max_ruby, "");
        assert_eq!(Some(ours), recorded, "{}", cop.name);
    }
}

/// Each pair of cop and file has one answer, however it is asked for.
#[test]
fn one_cop_is_asked_about_as_all_are() {
    let yaml = r#"
AllCops: {TargetRubyVersion: 3.0}
Layout/LineLength: {Exclude: ["lib/**/gen/**/*", "**/*_old.rb"]}
Style/Documentation: {Include: ["app/**/*.rb"], Exclude: ["app/models/**/*"]}
Style/Next: {Enabled: false}
Style/ItBlockParameter: {Enabled: true}
"#;
    let config = Config::from_yaml(yaml).unwrap();
    let cops = CopSet::new(config.clone(), &Selection::default()).unwrap();
    let paths = [
        "a.rb",
        "lib/a_old.rb",
        "lib/x/gen/y/a.rb",
        "app/a.rb",
        "app/models/user.rb",
        "Gemfile",
        "a.gemspec",
    ];
    let paths = paths.map(|path| join(&config.base_dir, path));
    let (mut on, mut off) = (0, 0);
    for path in paths.iter().map(String::as_str).chain([NO_FILE]) {
        let mask = cops.for_file(path, &[]);
        for cop in 0..config.registry().names().count() {
            let runs = cops.runs_on(cop, path);
            let name = config.registry().name(cop);
            assert_eq!(runs, mask.contains(cop), "{name} {path}");
            *if runs { &mut on } else { &mut off } += 1;
        }
    }
    assert!(on > 0 && off > 0);
    let opted_in = |cop: &str, path: &str| {
        let mask = cops.for_file(&join(&config.base_dir, path), &[cop.to_owned()]);
        mask.contains(config.registry().index(cop).unwrap())
    };
    assert!(opted_in("Style/Next", "a.rb"));
    assert!(opted_in("Style/ItBlockParameter", "a.rb"));
    assert!(!opted_in("Style/Documentation", "lib/a.rb"));
    let runs = |cop: &str, path: &str| {
        let cop = config.registry().index(cop).unwrap();
        cops.runs_on(cop, &join(&config.base_dir, path))
    };
    assert!(runs("Layout/LineLength", "a.rb"));
    assert!(!runs("Layout/LineLength", "lib/x/gen/y/a.rb"));
    assert!(!runs("Style/Documentation", "lib/a.rb"));
    assert!(!runs("Style/Documentation", "app/models/user.rb"));
    assert!(runs("Style/Documentation", "app/a.rb"));
    assert!(!runs("Style/Next", "a.rb"));
    assert!(!runs("Style/ItBlockParameter", "a.rb"));
}
