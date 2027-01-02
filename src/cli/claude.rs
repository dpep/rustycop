//! A hook for Claude Code: right after Claude edits a Ruby file, it hears of the
//! offenses that the edit brought in. DESIGN.md D15 has the reasons.

use super::args;
use super::lint::{FileReport, Linter, Offense, Request, Target};
use super::style::Style;
use super::{Files, Io, Run, SUCCESS, Stop, configured_args, not_run, other_version};
use crate::config::paths::{ascend, basename, dirname, exists, join};
use crate::config::{
    Config, ConfigStore, Env, FindOptions, Gems, LoadOptions, Value, find_files, relative,
};
use crate::fallback::{Command, Listener, Project};
use crate::versions::{Like, Version};
use serde_json::{Value as Json, json};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ops::ControlFlow;
use std::sync::Arc;

/// For Claude Code, 2 would be a message to Claude. With any other error the user
/// sees the first line of stderr.
const FAILED: u8 = 1;

/// Claude reads each line again with every later request.
const MOST_OFFENSES: usize = 10;

/// A file that was edited.
struct Edited {
    path: String,
    /// The directory that it is linted from.
    root: String,
    /// What was in it, if it isn't new.
    before: Option<Arc<str>>,
}

/// Reads an event from stdin and answers it on stdout.
pub(super) fn hook(env: &Env, io: &mut Io<'_>, linter: &dyn Linter) -> Result<u8, Stop> {
    let mut input = String::new();
    let event: Option<Json> = match io.input.read_to_string(&mut input) {
        Ok(_) => serde_json::from_str(&input).ok(),
        Err(_) => None,
    };
    let Some(event) = event else {
        writeln!(
            io.err,
            "rustycop: --claude-hook is for the settings of Claude Code, which puts a JSON object on \
             stdin. See {}/blob/main/docs/claude-code.md",
            env!("CARGO_PKG_REPOSITORY")
        )?;
        return Ok(FAILED);
    };
    let Some(edited) = Edited::new(&event, env) else {
        return Ok(SUCCESS);
    };
    match edited.feedback(env, linter) {
        Ok(None) => {}
        Ok(Some(text)) => {
            let output = json!({
                "hookSpecificOutput": {
                    "hookEventName": event["hook_event_name"],
                    "additionalContext": text,
                },
            });
            writeln!(io.out, "{output}")?;
        }
        Err(Stop::Message(why) | Stop::Usage(why) | Stop::HandOver(why)) => {
            writeln!(io.err, "rustycop: no feedback on edits: {why}")?;
            return Ok(FAILED);
        }
        Err(stop) => return Err(stop),
    }
    Ok(SUCCESS)
}

impl Edited {
    /// `None` if it is another event, or there is no config for RuboCop in the project.
    fn new(event: &Json, env: &Env) -> Option<Self> {
        if event["hook_event_name"] != "PostToolUse" {
            return None;
        }
        let real = |path: &str| {
            let path = std::fs::canonicalize(path).ok()?;
            path.into_os_string().into_string().ok()
        };
        let path = event["tool_input"]["file_path"].as_str()?;
        let dir = real(dirname(path))?;
        let project = env.var("CLAUDE_PROJECT_DIR");
        let project = real(project.or(event["cwd"].as_str())?)?;
        if dir != project && !dir.starts_with(&format!("{project}/")) {
            return None;
        }
        let has = |dir: &&str, name: &str| exists(&join(dir, name));
        let dirs = ascend(&dir, Some(&project)).filter(|dir| has(dir, ".rubocop.yml"));
        let dirs: Vec<&str> = dirs.collect();
        // RuboCop is run where its bundle is. Config further down is for a part of that.
        let mut nearest = dirs.iter();
        let root = nearest.find(|dir| has(dir, "Gemfile.lock") || has(dir, "gems.locked"));
        Some(Self {
            path: join(&dir, basename(path)),
            root: root.or(dirs.last())?.to_string(),
            before: event["tool_response"]["originalFile"]
                .as_str()
                .map(Arc::from),
        })
    }

    /// What to tell Claude, if anything.
    fn feedback(&self, env: &Env, linter: &dyn Linter) -> Result<Option<String>, Stop> {
        let env = Env {
            cwd: self.root.clone(),
            vars: env.vars.clone(),
        };
        let command = Command::find(&env);
        let version = match command.other_version() {
            None => None,
            Some(number) => {
                let version = Version::find(number);
                Some(version.ok_or_else(|| Stop::Message(other_version(number)))?)
            }
        };
        let like = version.map(|version| Like { version, linter });
        let linter = like.as_ref().map_or(linter, |like| like);
        let mut args = configured_args(&env)?;
        super::without_takeover(&mut args);
        let mut options = args::parse(&args)?;
        options.paths = vec![self.path.clone()];
        options.correcting = None;
        let mut run = Run {
            style: Style::for_messages(None, &env, false),
            options,
            stdin: None,
            env: &env,
            linter,
            version,
            has_started: Cell::new(false),
            corrected: RefCell::default(),
        };
        let load = LoadOptions {
            plugins: linter.plugins(),
            rubocop: match version {
                Some(_) => Gems::new(&env).locked_release("rubocop", &env),
                None => None,
            },
            ..run.options.load.clone()
        };
        let mut store = ConfigStore::new(
            env.clone(),
            load,
            run.options.config.as_deref(),
            run.options.force_default_config,
        )?;
        let find = FindOptions {
            force_exclusion: true,
            only_recognized: true,
            ..FindOptions::default()
        };
        if find_files(&mut store, run.paths(), &find)?.is_empty() {
            return Ok(None);
        }
        let config = store.for_cwd()?;
        run.qualify_cops(&config, &mut Vec::new())?;
        let (now, before, unchecked) = self.lint(&run, &config, &mut store)?;
        let fresh = brought_in(now, before);
        Ok(self.describe(fresh, &config, &unchecked))
    }

    /// Reports of the file as it is and as it was, and the cops that nobody ran.
    fn lint(
        &self,
        run: &Run<'_>,
        config: &Arc<Config>,
        store: &mut ConfigStore,
    ) -> Result<(FileReport, Option<FileReport>, BTreeSet<String>), Stop> {
        let mut project = Files {
            store,
            selection: run.options.selection.clone(),
            paths: run.paths(),
            by_config: HashMap::new(),
        };
        let cops = project.cops_for(&self.path)?;
        let target = |text| Target {
            path: self.path.clone(),
            cops: cops.clone(),
            text,
        };
        let mut targets = vec![target(None)];
        targets.extend(self.before.clone().map(|text| target(Some(text))));
        let request = Request {
            ignore_directives: run.options.ignore_disable_comments,
            except: run.options.selection.except.clone(),
            ..Request::default()
        };
        let mut reports = Vec::new();
        let listener = Listener {
            started: &mut |_, _| Ok(()),
            each: &mut |_, report| {
                reports.push(report);
                ControlFlow::Continue(())
            },
        };
        let known = run.lint_known(config, &targets, &request, &mut project, listener)?;
        let unchecked = match known {
            Some(known) => known.unchecked,
            None => not_run(&[cops], run.linter),
        };
        let mut reports = reports.into_iter();
        let now = reports.next().unwrap_or_default();
        Ok((now, reports.next(), unchecked))
    }

    fn describe(
        &self,
        offenses: Vec<Offense>,
        config: &Config,
        unchecked: &BTreeSet<String>,
    ) -> Option<String> {
        // Cops that RuboCop keeps from correcting code that is being written. The next
        // edit may well use the variable.
        let waits = |cop: &str| {
            let defaults = config.default_section(cop);
            let mode = defaults.and_then(|options| options.get("AutoCorrect"));
            matches!(mode, Some(Value::Str(mode)) if mode == "contextual")
        };
        let is_corrected = |offense: &Offense| {
            let options = config.options(&offense.cop);
            let is_on = |key| options.get(key).is_none_or(Value::is_truthy);
            let is_safe = offense.correction.as_ref().is_none_or(|fix| fix.safe);
            offense.correctable && is_safe && is_on("Safe") && is_on("SafeAutoCorrect")
        };
        let offenses = offenses.into_iter().filter(|offense| !waits(&offense.cop));
        let (corrected, to_fix): (Vec<Offense>, Vec<Offense>) = offenses.partition(is_corrected);
        if corrected.is_empty() && to_fix.is_empty() {
            return None;
        }
        let path = relative(&self.path, &self.root);
        let mut lines = vec![format!(
            "RuboCop offenses that this edit brought into {path}:"
        )];
        for offense in to_fix.iter().take(MOST_OFFENSES) {
            let message = offense.message.lines().next().unwrap_or_default();
            lines.push(format!(
                "  line {}: {}: {message}",
                offense.at.start_line, offense.cop
            ));
        }
        if let Some(more @ 1..) = to_fix.len().checked_sub(MOST_OFFENSES) {
            lines.push(format!("  and {more} more"));
        }
        if !corrected.is_empty() {
            let mut places: BTreeMap<&str, BTreeSet<u32>> = BTreeMap::new();
            for offense in &corrected {
                let lines = places.entry(&offense.cop).or_default();
                lines.insert(offense.at.start_line);
            }
            let cops = places.iter().take(MOST_OFFENSES).map(|(cop, lines)| {
                let lines: Vec<String> = lines.iter().take(3).map(u32::to_string).collect();
                format!("{cop} ({})", lines.join(", "))
            });
            let cops: Vec<String> = cops.collect();
            lines.push(format!(
                "  `rustycop -a {path}` can correct these when the edits are done: {}",
                cops.join(", ")
            ));
        }
        if !unchecked.is_empty() {
            lines.push(format!(
                "  Not checked: {} that only RuboCop can run",
                super::format::count(unchecked.len(), "cop")
            ));
        }
        Some(lines.join("\n"))
    }
}

/// The offenses of `now` that weren't there before. Lines move and counts in
/// messages change, so those don't tell offenses apart.
fn brought_in(now: FileReport, before: Option<FileReport>) -> Vec<Offense> {
    let mut known: HashMap<(Arc<str>, String, String), usize> = HashMap::new();
    for offense in before.iter().flat_map(|report| counted(&report.offenses)) {
        *known
            .entry(identity(offense, before.as_ref().map_or("", |b| &b.text)))
            .or_default() += 1;
    }
    let mut fresh: Vec<Offense> = counted(&now.offenses).cloned().collect();
    fresh.retain(
        |offense| match known.get_mut(&identity(offense, &now.text)) {
            Some(left @ 1..) => {
                *left -= 1;
                false
            }
            _ => true,
        },
    );
    fresh.sort_by(|a, b| (a.at.start_line, &a.cop).cmp(&(b.at.start_line, &b.cop)));
    fresh.dedup_by(|a, b| {
        (a.at.start_line, &a.cop, &a.message) == (b.at.start_line, &b.cop, &b.message)
    });
    fresh
}

fn counted(offenses: &[Offense]) -> impl Iterator<Item = &Offense> {
    offenses
        .iter()
        .filter(|offense| offense.suppressed.is_none())
}

fn identity(offense: &Offense, text: &str) -> (Arc<str>, String, String) {
    let line = offense.at.start_line.saturating_sub(1) as usize;
    let line = text.lines().nth(line).unwrap_or_default().trim();
    let message = offense.message.chars().filter(|c| !c.is_ascii_digit());
    (offense.cop.clone(), message.collect(), line.into())
}
