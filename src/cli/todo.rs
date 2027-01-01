//! `--auto-gen-config`: writes `.rubocop_todo.yml` with settings that allow all
//! offenses, as RuboCop's `AutoGenerateConfig` and `DisabledConfigFormatter` do.
//!
//! The file then hides offenses for years, so a wrong line is a silent failure.
//! Where we lack a fact, RuboCop generates the whole file.
//!
//! RuboCop changes the config on disk as it goes. Here the phases read it from
//! memory, and the files are written at the end.

use super::report::FileResult;
use super::{Io, Profile, Run, Stop, args};
use crate::config::paths::dirname;
use crate::config::{Config, ConfigFiles, ConfigStore, Env, LoadOptions, Map, Value, join, yaml};
use crate::cop::{Allowed, Settings};
use crate::fallback::Corrections;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::sync::Arc;

const TODO: &str = ".rubocop_todo.yml";
const DOTFILE: &str = ".rubocop.yml";
const LINE_LENGTH: &str = "Layout/LineLength";

const PHASE_1: &str = "Phase 1 of 2: run Layout/LineLength cop";
const PHASE_2: &str = "Phase 2 of 2: run all cops";

/// RuboCop's `DEFAULT_MAXIMUM_EXCLUSION_ITEMS`
const EXCLUDE_LIMIT: usize = 15;

/// Options that only `--auto-gen-config` has.
#[derive(Clone, Debug, Default)]
pub(super) struct TodoOptions {
    pub(super) only_exclude: Option<bool>,
    /// Digits, as written.
    pub(super) exclude_limit: Option<String>,
    pub(super) no_exclude_limit: bool,
    pub(super) offense_counts: Option<bool>,
    pub(super) timestamp: Option<bool>,
    pub(super) enforced_style: Option<bool>,
}

/// Default settings that the comments in a todo file leave out.
const UNLISTED: [&str; 15] = [
    "AutoCorrect",
    "Description",
    "Enabled",
    "Exclude",
    "Include",
    "Preview",
    "Reference",
    "References",
    "Safe",
    "SafeAutoCorrect",
    "Severity",
    "StyleGuide",
    "VersionAdded",
    "VersionChanged",
    "VersionRemoved",
];

/// What a run finds for a todo file.
#[derive(Default)]
pub(super) struct Facts {
    /// By cop, with the files. Anew in each phase.
    offenses: BTreeMap<String, (usize, BTreeSet<String>)>,
    /// By cop, over both phases.
    settings: BTreeMap<String, Settings>,
    pub(super) corrections: Corrections,
    /// Why there can't be a todo file.
    pub(super) missing: Option<String>,
}

impl Facts {
    /// Takes in a file. Files come in the order that RuboCop inspects them.
    pub(super) fn add(
        &mut self,
        file: &FileResult,
        allowed: &[(Arc<str>, Allowed)],
        unsupported: Option<&str>,
        env: &Env,
    ) {
        let path = env.smart(&file.path);
        if let Some(reason) = unsupported {
            self.missing = Some(format!("rustycop can't read {path}: {reason}"));
        } else if !file.errors.is_empty() {
            self.missing = Some(format!("a cop failed on {path}"));
        }
        for (cop, allowed) in allowed {
            if !allowed.is_known() {
                let reason = format!("only RuboCop can tell what would allow {cop} in {path}");
                self.missing = Some(reason);
            }
            let settings = self.settings.entry(cop.to_string()).or_default();
            settings.add(allowed);
        }
        for offense in &file.offenses {
            let (count, files) = self.offenses.entry(offense.cop.to_string()).or_default();
            *count += 1;
            files.insert(file.path.clone());
        }
    }
}

/// A config file to write.
struct Change {
    path: String,
    /// What is on disk.
    old: Option<String>,
    new: String,
}

impl Change {
    fn to(path: String) -> Result<Self, Stop> {
        let old = match std::fs::read(&path) {
            Ok(bytes) => Some(
                String::from_utf8(bytes)
                    .map_err(|_| Stop::HandOver(format!("{path} is not UTF-8")))?,
            ),
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => return Err(Stop::Message(format!("Error: {path}: {error}"))),
        };
        Ok(Self {
            new: String::new(),
            path,
            old,
        })
    }

    /// Fails if someone else changed the file since we read it.
    fn check(&self) -> Result<(), Stop> {
        let now = std::fs::read(&self.path).ok();
        if now.as_deref() == self.old.as_ref().map(String::as_bytes) {
            return Ok(());
        }
        Err(Stop::Message(format!(
            "Error: {} changed while rustycop was running, so no file was written. Run it again.",
            self.path
        )))
    }

    /// Readers see the old file or the new one, never a part.
    fn write(&self) -> Result<(), Stop> {
        // A link stays one.
        let path = std::fs::canonicalize(&self.path).unwrap_or_else(|_| self.path.clone().into());
        let mode = std::fs::metadata(&path).map(|meta| meta.permissions().mode());
        let part = path.with_extension(format!("yml.{}", std::process::id()));
        let write = || {
            std::fs::write(&part, &self.new)?;
            if let Ok(mode) = mode {
                std::fs::set_permissions(&part, std::fs::Permissions::from_mode(mode))?;
            }
            std::fs::rename(&part, &path)
        };
        write().map_err(|error| {
            let _ = std::fs::remove_file(&part);
            Stop::Message(format!("Error: {}: {error}", self.path))
        })
    }
}

/// The command line with what `--regenerate-todo` takes from the todo file, which
/// the options given now beat.
pub(super) fn with_last_options(args: &[String], env: &Env) -> Result<Vec<String>, Stop> {
    let text = std::fs::read_to_string(env.expand(TODO)).unwrap_or_default();
    let line = text.lines().take(2).last().unwrap_or_default();
    let command = line.split_once("`rubocop ").map(|(_, rest)| rest);
    let command = command.and_then(|rest| rest.split_once('`'));
    let mut all: Vec<String> = match command {
        Some((command, _)) => command.split_whitespace().map(str::to_string).collect(),
        None => vec!["--auto-gen-config".into()],
    };
    let last = args::parse(&all)?;
    if !last.auto_gen_config || !last.paths.is_empty() || last.needs_rubocop.is_some() {
        return Err(Stop::HandOver(format!(
            "{TODO} was made by `rubocop {}`",
            all.join(" ")
        )));
    }
    all.extend_from_slice(args);
    Ok(all)
}

/// RuboCop empties a cache of its own for `--auto-gen-config`, but
/// `RUBOCOP_CACHE_ROOT` leads it to the one it always uses. Results from there
/// lack the settings that would allow an offense, and RuboCop then writes longer
/// files that fit less. Without the variable it does what it means to.
pub(super) fn with_fresh_cache(env: &Env) -> Env {
    let mut env = env.clone();
    env.vars.remove("RUBOCOP_CACHE_ROOT");
    env
}

/// Runs both phases and writes the files.
pub(super) fn generate(
    run: &mut Run<'_>,
    io: &mut Io<'_>,
    profile: &mut Profile,
    said: &mut Vec<String>,
) -> Result<(), Stop> {
    // If RuboCop takes over, it prints everything itself.
    let mut held = Vec::new();
    let result = {
        let mut io = Io {
            input: &mut *io.input,
            out: if io.out_is_terminal {
                &mut *io.out
            } else {
                &mut held
            },
            err: &mut *io.err,
            out_is_terminal: io.out_is_terminal,
            err_is_terminal: io.err_is_terminal,
        };
        phases(run, &mut io, profile, said)
    };
    if !matches!(result, Err(Stop::HandOver(_))) {
        io.out.write_all(&held)?;
    }
    result
}

fn phases(
    run: &mut Run<'_>,
    io: &mut Io<'_>,
    profile: &mut Profile,
    said: &mut Vec<String>,
) -> Result<(), Stop> {
    let env = run.env;
    let limit = run
        .options
        .todo
        .exclude_limit
        .as_deref()
        .unwrap_or_default();
    if limit.len() > 1 && limit.starts_with('0') {
        return Err(Stop::HandOver(format!(
            "`--exclude-limit {limit}` is octal in Ruby"
        )));
    }
    let load = LoadOptions {
        plugins: run.linter.plugins(),
        ..run.options.load.clone()
    };
    let config_file = run.options.config.clone();
    let open = |files: &ConfigFiles| {
        let load = LoadOptions {
            files: files.clone(),
            ..load.clone()
        };
        ConfigStore::new(env.clone(), load, config_file.as_deref(), false)
    };

    let mut todo = Change::to(join(&env.cwd, TODO))?;
    let config_path = env.expand(config_file.as_deref().unwrap_or(DOTFILE));
    let mut dotfile = Change::to(config_path)?;
    let inherited = path_from(&dotfile.path, &env.cwd)?;
    let inherits = add_inheritance(dotfile.old.as_deref(), &inherited)?;
    let adds = inherits.is_some();
    dotfile.new = inherits.or_else(|| dotfile.old.clone()).unwrap_or_default();
    if adds {
        writeln!(
            io.out,
            "Added inheritance from `{inherited}` in `{DOTFILE}`."
        )?;
    }
    let files_with = |text: &str| -> ConfigFiles {
        let config = (dotfile.path.clone(), dotfile.new.clone());
        Arc::new([config, (todo.path.clone(), text.to_string())].into())
    };
    let empty = files_with("");

    let mut store = open(&empty)?;
    let config = store.for_cwd()?;
    // RuboCop copies excludes from here, whatever `--config` says.
    let excludes = match &config_file {
        None => config.clone(),
        Some(_) => {
            let load = LoadOptions {
                files: empty.clone(),
                ..load.clone()
            };
            ConfigStore::new(env.clone(), load, None, false)?.for_cwd()?
        }
    };
    let mut facts = Facts::default();
    let mut line_length = String::new();
    let options = &run.options;
    let skipped = if options.todo.only_exclude == Some(true) {
        "because only excludes will be generated due to `--auto-gen-only-exclude` flag"
    } else if !config
        .for_cop(LINE_LENGTH)
        .get("Enabled")
        .is_some_and(Value::is_truthy)
    {
        "because Layout/LineLength is disabled"
    } else if has_own_max(&config, LINE_LENGTH) {
        "because the default Layout/LineLength:Max is overridden"
    } else if options.selection.only.is_some() {
        "because a list of cops is passed to the `--only` flag"
    } else {
        ""
    };
    if skipped.is_empty() {
        writeln!(io.out, "{}", run.style.yellow(PHASE_1))?;
        run.options.selection.only = Some(vec![LINE_LENGTH.into()]);
        let result = phase(
            run, io, &mut store, &empty, &mut facts, &excludes, profile, said,
        );
        run.options.selection.only = None;
        let text = result?;
        let comments = text
            .split_inclusive('\n')
            .take_while(|line| line.starts_with('#'));
        line_length = text[comments.map(str::len).sum()..].into();
        store = open(&files_with(&text))?;
    } else {
        let line = format!("{PHASE_1} (skipped {skipped})");
        writeln!(io.out, "{}", run.style.yellow(&line))?;
    }
    writeln!(io.out, "{}", run.style.yellow(PHASE_2))?;
    let text = phase(
        run, io, &mut store, &empty, &mut facts, &excludes, profile, said,
    )?;
    todo.new = text + &line_length;

    todo.check()?;
    dotfile.check()?;
    // In this order, so that config never inherits from a file that isn't there.
    todo.write()?;
    if adds {
        dotfile.write()?;
    }
    Ok(())
}

/// One run over all files, and the todo file for it. `late` are the config files
/// from when RuboCop starts to inspect: it empties the todo file first, which the
/// configs of subdirectories then inherit from.
#[allow(clippy::too_many_arguments)]
fn phase(
    run: &mut Run<'_>,
    io: &mut Io<'_>,
    store: &mut ConfigStore,
    late: &ConfigFiles,
    facts: &mut Facts,
    excludes: &Config,
    profile: &mut Profile,
    said: &mut Vec<String>,
) -> Result<String, Stop> {
    for warning in store.take_warnings() {
        if !said.contains(&warning) {
            writeln!(io.err, "{warning}")?;
            said.push(warning);
        }
    }
    let config = store.for_cwd()?;
    facts.offenses.clear();
    let files = run.find_files(store)?;
    run.check(io, store, files, Some((late, facts)), profile, said)?;
    let mut writer = Writer {
        options: &run.options,
        config: &config,
        excludes,
        env: run.env,
        warnings: Vec::new(),
    };
    let text = writer.file(facts)?;
    for warning in writer.warnings {
        writeln!(io.err, "{warning}")?;
    }
    writeln!(run.stream(io), "Created {TODO}.")?;
    Ok(text)
}

/// `DisabledConfigFormatter`
struct Writer<'a> {
    options: &'a args::Options,
    /// The working directory's.
    config: &'a Config,
    /// The same as RuboCop reads it while it writes the todo file.
    excludes: &'a Config,
    env: &'a Env,
    warnings: Vec<String>,
}

impl Writer<'_> {
    fn file(&mut self, facts: &Facts) -> Result<String, Stop> {
        let todo = &self.options.todo;
        let timestamp = match todo.timestamp {
            Some(false) => String::new(),
            _ => format!(
                "on {} ",
                utc(std::time::UNIX_EPOCH.elapsed().unwrap_or_default())
            ),
        };
        let mut out = format!(
            "# This configuration was generated by\n\
             # `{}`\n\
             # {timestamp}using RuboCop version {}.\n\
             # The point is for the user to remove these configuration records\n\
             # one by one as the offenses are removed from the code base.\n\
             # Note that changes in the inspected code, or installation of new\n\
             # versions of RuboCop, may require this file to be generated again.\n",
            self.command(),
            super::RUBOCOP_VERSION
        );
        for (cop, (count, files)) in &facts.offenses {
            // Nothing can disable it.
            if cop == super::lint::SYNTAX {
                continue;
            }
            let settings = facts.settings.get(cop).cloned().unwrap_or_default();
            out.push('\n');
            out.push_str(&self.cop(cop, *count, files, settings, &facts.corrections)?);
        }
        Ok(out)
    }

    fn command(&self) -> String {
        let args::Options {
            selection, todo, ..
        } = self.options;
        let mut out = String::from("rubocop --auto-gen-config");
        let mut add = |on: bool, flag: &str| {
            if on {
                out.push(' ');
                out.push_str(flag);
            }
        };
        add(todo.only_exclude == Some(true), "--auto-gen-only-exclude");
        add(selection.disable_pending, "--disable-pending-cops");
        add(selection.enable_pending, "--enable-pending-cops");
        add(selection.preview == Some(true), "--preview");
        add(selection.preview == Some(false), "--no-preview");
        add(todo.no_exclude_limit, "--no-exclude-limit");
        let limit = self.limit();
        if todo.exclude_limit.is_some() && !todo.no_exclude_limit {
            add(true, &format!("--exclude-limit {limit}"));
        }
        add(todo.offense_counts == Some(false), "--no-offense-counts");
        add(todo.timestamp == Some(false), "--no-auto-gen-timestamp");
        add(
            todo.enforced_style == Some(false),
            "--no-auto-gen-enforced-style",
        );
        out
    }

    /// How many files a cop may have to exclude before it is disabled.
    fn limit(&self) -> usize {
        let given = self.options.todo.exclude_limit.as_deref();
        given.map_or(EXCLUDE_LIMIT, |digits| digits.parse().unwrap_or(usize::MAX))
    }

    fn cop(
        &mut self,
        cop: &str,
        count: usize,
        files: &BTreeSet<String>,
        mut settings: Settings,
        corrections: &Corrections,
    ) -> Result<String, Stop> {
        let todo = &self.options.todo;
        let defaults = self.config.default_section(cop);
        if !settings.limits.is_empty() {
            if defaults.is_none() {
                return Err(Stop::HandOver(format!("{cop} has no default settings")));
            }
            let is_allowed = !has_own_max(self.config, cop) && !todo.no_exclude_limit;
            if is_allowed && (todo.only_exclude != Some(true) || files.len() > self.limit()) {
                settings.use_limits();
            }
        }

        let mut out = String::new();
        if todo.offense_counts != Some(false) {
            let _ = writeln!(out, "# Offense count: {count}");
        }
        let corrects = corrections.get(cop).copied();
        let corrects = corrects.unwrap_or_else(|| self.config.correction_safety(cop));
        let shown = defaults.or_else(|| self.config.section(cop));
        if corrects.is_some() {
            let is = |key| shown.and_then(|o| o.get(key)).is_none_or(Value::is_truthy);
            out.push_str(match is("Safe") && is("SafeAutoCorrect") {
                true => "# This cop supports safe autocorrection (--autocorrect).\n",
                false => "# This cop supports unsafe autocorrection (--autocorrect-all).\n",
            });
        }
        if let Some(shown) = shown {
            comment_on_settings(&mut out, shown, &settings.options);
        }

        let _ = writeln!(out, "{cop}:");
        let is_wanted = |option: &str| {
            todo.enforced_style != Some(false) || !option.starts_with("EnforcedStyle")
        };
        let options = settings
            .options
            .iter()
            .filter(|(option, _)| is_wanted(option));
        let before = out.len();
        for (option, value) in options {
            let _ = writeln!(out, "  {option}: {value}");
        }
        if out.len() > before {
            return Ok(out);
        }
        if !todo.no_exclude_limit && files.len() > self.limit() {
            out.push_str("  Enabled: false\n");
            return Ok(out);
        }
        out.push_str("  Exclude:\n");
        for path in self.excluded(cop, files)? {
            let _ = match &path {
                Value::Regexp(regexp) => {
                    let source = regexp.rsplit_once('/').map_or("", |(source, _)| source);
                    writeln!(out, "    - !ruby/regexp {source}/")
                }
                path => {
                    let path = path.to_string();
                    let path = relative_path(&path, &self.env.cwd).unwrap_or(path);
                    writeln!(out, "    - '{path}'")
                }
            };
        }
        Ok(out)
    }

    /// The files, after what config already excludes: the todo file's list takes
    /// the place of that, unless they are merged.
    fn excluded(&mut self, cop: &str, files: &BTreeSet<String>) -> Result<Vec<Value>, Stop> {
        let config = self.excludes;
        let files = files.iter().cloned().map(Value::Str);
        let section = config.section(cop);
        let merges = |options: Option<&Map>| {
            let merged = options
                .and_then(|options| options.section("inherit_mode"))
                .and_then(|mode| mode.get("merge"));
            merged.is_some_and(|keys| keys.to_list().contains(&Value::Str("Exclude".into())))
        };
        let is_preview = self.options.selection.preview;
        let is_preview =
            is_preview.unwrap_or(config.all_cops("Preview") == Some(&Value::Bool(true)));
        if merges(Some(config.settings())) || merges(section) || is_preview {
            return Ok(files.collect());
        }
        let known = section.and_then(|options| options.get("Exclude"));
        let known = known.filter(|known| known.is_truthy());
        if let Some(known) = known {
            let Some(defaults) = config.default_section(cop) else {
                return Err(Stop::HandOver(format!("{cop} has no default settings")));
            };
            if defaults.get("Exclude") != Some(known) {
                self.warnings.push(format!(
                    "`{cop}: Exclude` in `{}` overrides a generated `Exclude` in `{TODO}`. \
                     Either remove `{cop}: Exclude` or add `inherit_mode: merge: - Exclude`.",
                    config.smart_path()
                ));
            }
        }
        let mut all: Vec<Value> = Vec::new();
        for path in known
            .map(Value::to_list)
            .unwrap_or_default()
            .into_iter()
            .chain(files)
        {
            if !all.contains(&path) {
                all.push(path);
            }
        }
        Ok(all)
    }
}

/// Names the settings that could be changed instead.
fn comment_on_settings(out: &mut String, defaults: &Map, used: &[(String, String)]) {
    let is_listed =
        |key: &str| !UNLISTED.contains(&key) && !used.iter().any(|(option, _)| option == key);
    let params: Vec<(&str, &Value)> = defaults.iter().filter(|(key, _)| is_listed(key)).collect();
    if params.is_empty() {
        return;
    }
    let names = params.iter().map(|(key, _)| *key);
    let names: Vec<&str> = names.filter(|key| !key.starts_with("Supported")).collect();
    let _ = writeln!(out, "# Configuration parameters: {}.", names.join(", "));
    for (key, value) in params {
        let mut values: Vec<String> = Vec::new();
        for value in value.as_list().unwrap_or_default() {
            let text = match value {
                Value::Null => "~".into(),
                value => joined(value),
            };
            if !values.contains(&text) {
                values.push(text);
            }
        }
        if !values.is_empty() {
            let _ = writeln!(out, "# {key}: {}", values.join(", "));
        }
    }
}

/// As `Array#join` prints an element.
fn joined(value: &Value) -> String {
    match value {
        Value::List(list) => list.iter().map(joined).collect::<Vec<_>>().join(", "),
        Value::Regexp(regexp) => regexp_to_s(regexp),
        other => other.to_string(),
    }
}

/// `Regexp#to_s`, from `/source/flags`.
fn regexp_to_s(regexp: &str) -> String {
    let (source, flags) = regexp.rsplit_once('/').unwrap_or_default();
    let source = source.strip_prefix('/').unwrap_or(source);
    let (on, off): (String, String) = "mix".chars().partition(|flag| flags.contains(*flag));
    let mut out = format!("(?{on}");
    if !off.is_empty() {
        let _ = write!(out, "-{off}");
    }
    out.push(':');
    let mut is_escaped = false;
    for c in source.chars() {
        if c == '/' && !is_escaped {
            out.push('\\');
        }
        is_escaped = c == '\\' && !is_escaped;
        out.push(c);
    }
    out.push(')');
    out
}

/// Whether config sets another `Max` than the default.
fn has_own_max(config: &Config, cop: &str) -> bool {
    let default = config
        .default_section(cop)
        .and_then(|options| options.get("Max"));
    config.for_cop(cop).get("Max") != default
}

/// The config file's text with the todo file as the first that it inherits from,
/// or `None` if it has it.
fn add_inheritance(text: Option<&str>, todo: &str) -> Result<Option<String>, Stop> {
    let mut parents = vec![todo.to_string()];
    if let Some(text) = text {
        // It has been loaded before, so it reads.
        let root = yaml::parse(text).map(|document| document.root);
        let inherited = match &root {
            Ok(Value::Map(hash)) => hash.get("inherit_from").map(Value::to_list),
            _ => None,
        };
        let inherited = inherited.unwrap_or_default();
        if inherited.iter().any(|parent| parent.as_str() == Some(todo)) {
            return Ok(None);
        }
        parents.extend(inherited.iter().map(Value::to_string));
    }
    let parents = match &parents[..] {
        [todo] => format!(" {todo}"),
        several => format!("\n  - {}", several.join("\n  - ")),
    };
    let entry = format!("inherit_from:{parents}\n\n");

    let text = text.unwrap_or_default();
    let mut lines: Vec<&str> = match text.trim().is_empty() {
        true => Vec::new(),
        false => text.split('\n').collect(),
    };
    let out = match inheritance(&lines) {
        Some(at) => {
            let (before, rest) = (&lines[..at.start], &lines[at.end..]);
            let rest = rest.join("\n");
            let before: String = before.iter().flat_map(|line| [line, "\n"]).collect();
            format!("{before}{entry}{}", rest.trim_start_matches('\n'))
        }
        None => {
            let start = lines.iter().position(|line| is_document_start(line));
            let rest = lines.split_off(start.map_or(0, |line| line + 1)).join("\n");
            let before: String = lines.iter().flat_map(|line| [line, "\n"]).collect();
            format!("{before}{entry}{}", rest.trim_start_matches('\n'))
        }
    };
    let end = out.trim_end_matches('\n');
    Ok(Some(match out.len() - end.len() {
        0 => out,
        _ => format!("{end}\n"),
    }))
}

/// The lines of the `inherit_from` entry, as RuboCop's patterns find them.
fn inheritance(lines: &[&str]) -> Option<std::ops::Range<usize>> {
    let values = || lines.iter().map(|line| line.strip_prefix("inherit_from:"));
    if let Some(at) = values().position(|value| value.is_some_and(|value| !value.is_empty())) {
        return Some(at..at + 1);
    }
    values().enumerate().find_map(|(at, value)| {
        value?;
        let is_item = |line: &&&str| {
            let item = line.trim_start_matches(' ').strip_prefix('-');
            item.is_some_and(|item| !item.is_empty())
        };
        let items = lines[at + 1..].iter().take_while(is_item).count();
        (items > 0).then_some(at..at + 1 + items)
    })
}

/// `/\A---(\s+#|\s*\z)/`
fn is_document_start(line: &str) -> bool {
    line.strip_prefix("---").is_some_and(|rest| {
        let comment = rest.trim_start();
        comment.is_empty() || (comment.starts_with('#') && comment.len() < rest.len())
    })
}

/// The todo file's path for the config file's `inherit_from`.
fn path_from(config: &str, cwd: &str) -> Result<String, Stop> {
    let dir = dirname(config);
    if dir == cwd {
        return Ok(TODO.into());
    }
    let real = std::fs::canonicalize(config);
    let real = real.map_err(|error| Stop::Message(format!("Error: {config}: {error}")))?;
    let real = real.to_string_lossy();
    let dir = dirname(&real);
    if dir == cwd {
        return Ok(TODO.into());
    }
    let todo = relative_path(cwd, dir).unwrap_or_else(|| cwd.into());
    Ok(format!("{todo}/{TODO}"))
}

/// `Pathname#relative_path_from`, for an absolute path.
fn relative_path(path: &str, from: &str) -> Option<String> {
    let parts = |path: &str| {
        let mut parts: Vec<String> = Vec::new();
        for part in path.split('/') {
            match part {
                "" | "." => {}
                ".." => {
                    parts.pop();
                }
                part => parts.push(part.into()),
            }
        }
        parts
    };
    if !path.starts_with('/') {
        return None;
    }
    let (path, from) = (parts(path), parts(from));
    let shared = path.iter().zip(&from).take_while(|(a, b)| a == b).count();
    let up = std::iter::repeat_n("..".to_string(), from.len() - shared);
    let path: Vec<String> = up.chain(path[shared..].iter().cloned()).collect();
    Some(match path.is_empty() {
        true => ".".into(),
        false => path.join("/"),
    })
}

/// Ruby's `Time#to_s` in UTC.
fn utc(since_1970: std::time::Duration) -> String {
    let seconds = since_1970.as_secs();
    let (mut day, second) = (seconds / 86_400, seconds % 86_400);
    let mut year = 1970;
    let is_leap = |year: u64| year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    while day >= 365 + u64::from(is_leap(year)) {
        day -= 365 + u64::from(is_leap(year));
        year += 1;
    }
    let february = 28 + u64::from(is_leap(year));
    let mut month = 1;
    for days in [31, february, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31] {
        if day < days {
            break;
        }
        day -= days;
        month += 1;
    }
    let (hour, minute) = (second / 3600, second / 60 % 60);
    format!(
        "{year}-{month:02}-{:02} {hour:02}:{minute:02}:{:02} UTC",
        day + 1,
        second % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_todo_file_goes_first_in_config() {
        for (text, expected) in [
            (None, "inherit_from: .rubocop_todo.yml\n"),
            (Some(" \n"), "inherit_from: .rubocop_todo.yml\n"),
            (
                Some("A: 1\n\n\n"),
                "inherit_from: .rubocop_todo.yml\n\nA: 1\n",
            ),
            (
                Some("--- # x\n\nA: 1"),
                "--- # x\ninherit_from: .rubocop_todo.yml\n\nA: 1",
            ),
            (
                Some("A: 1\ninherit_from: a.yml\nB: 1\n"),
                "A: 1\ninherit_from:\n  - .rubocop_todo.yml\n  - a.yml\n\nB: 1\n",
            ),
            (
                Some("inherit_from:\n- a.yml\n- b.yml\n\nB: 1\n"),
                "inherit_from:\n  - .rubocop_todo.yml\n  - a.yml\n  - b.yml\n\nB: 1\n",
            ),
        ] {
            let Ok(Some(ours)) = add_inheritance(text, TODO) else {
                panic!("{text:?}")
            };
            assert_eq!(ours, expected, "{text:?}");
        }
        let has = Some("inherit_from: [a.yml, .rubocop_todo.yml]\n");
        assert!(matches!(add_inheritance(has, TODO), Ok(None)));
    }

    #[test]
    fn paths_regexps_and_times_as_ruby_prints_them() {
        let relative = |path| relative_path(path, "/a/b");
        assert_eq!(relative("/a/b/c.rb").as_deref(), Some("c.rb"));
        assert_eq!(relative("/a/bc/**/*").as_deref(), Some("../bc/**/*"));
        assert_eq!(relative("c.rb"), None);
        assert_eq!(regexp_to_s("/a/"), "(?-mix:a)");
        assert_eq!(regexp_to_s(r"/(^|\s)a/b\/c$/xi"), r"(?ix-m:(^|\s)a\/b\/c$)");
        let at = |seconds| utc(std::time::Duration::from_secs(seconds));
        assert_eq!(at(951_782_400), "2000-02-29 00:00:00 UTC");
        assert_eq!(at(1_798_761_599), "2026-12-31 23:59:59 UTC");
    }
}
