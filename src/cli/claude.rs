//! Hooks for Claude Code. Right after Claude edits a Ruby file, it hears of the
//! offenses that the edit brought in, and when it is done, of those that are left.
//! DESIGN.md D15 has the reasons.

mod session;

use super::args;
use super::lint::{FileReport, Linter, Offense, Request, Target};
use super::style::Style;
use super::{Files, Io, Run, SUCCESS, Stop, collect, configured_args, format, not_run};
use super::{other_version, without_takeover};
use crate::config::paths::{ascend, basename, dirname, exists, join};
use crate::config::{
    Config, ConfigStore, Env, FindOptions, Gems, LoadOptions, Value, find_files, relative,
};
use crate::fallback::{Command, Known, Project};
use crate::versions::{Like, Version, WithGems};
use serde_json::{Value as Json, json};
use session::Session;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// For Claude Code, 2 would be a message to Claude. With any other error the user
/// sees the first line of stderr.
const FAILED: u8 = 1;

/// Claude reads each line again with every later request.
const MOST_OFFENSES: usize = 10;

/// How long the check at the end waits for RuboCop. Has to leave time before the
/// hook's own timeout, as Claude Code says nothing of a hook that it stops.
const WAIT: Duration = Duration::from_secs(8);

/// A file that was edited.
struct Edited {
    path: String,
    /// The directory that it is linted from.
    root: String,
    /// What was in it, if it isn't new.
    before: Option<Arc<str>>,
}

/// What a check has to say, and to whom.
#[derive(Default)]
struct Answer {
    claude: Option<String>,
    user: Option<String>,
}

/// The new offenses of a file.
struct Fresh {
    path: String,
    config: Arc<Config>,
    offenses: Vec<Offense>,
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
    let session = Session::of(&event, env);
    let answer = match event["hook_event_name"].as_str() {
        Some("PostToolUse") => match Edited::new(&event, env) {
            Some(edited) => after_edit(&edited, session.as_ref(), env, linter),
            None => Ok(Answer::default()),
        },
        Some("Stop") if !goes_on(&event) => match session {
            Some(session) => at_the_end(session.take_edits(), env, linter),
            None => Ok(Answer::default()),
        },
        _ => Ok(Answer::default()),
    };
    match answer {
        Ok(Answer { claude, user }) => {
            let mut output = serde_json::Map::new();
            if let Some(text) = claude {
                let context = json!({
                    "hookEventName": event["hook_event_name"],
                    "additionalContext": text,
                });
                output.insert("hookSpecificOutput".into(), context);
            }
            if let Some(text) = user {
                output.insert("systemMessage".into(), text.into());
            }
            if !output.is_empty() {
                writeln!(io.out, "{}", Json::Object(output))?;
            }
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
    /// `None` if it is outside the project, or that has no config for RuboCop.
    fn new(event: &Json, env: &Env) -> Option<Self> {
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
}

/// Whether Claude will be back here anyway. It gets one round for what is left, and
/// waits for subagents, whose edits are part of its own.
fn goes_on(event: &Json) -> bool {
    let tasks = event["background_tasks"].as_array();
    let mut kinds = tasks.into_iter().flatten().map(|task| &task["type"]);
    event["stop_hook_active"] == true
        || kinds.any(|kind| *kind == "subagent" || *kind == "workflow")
}

/// What to tell Claude of an edit, if anything. Only what is known without Ruby.
fn after_edit(
    edited: &Edited,
    session: Option<&Session>,
    env: &Env,
    linter: &dyn Linter,
) -> Result<Answer, Stop> {
    let paths = vec![edited.path.clone()];
    let claude = in_project(&edited.root, paths, env, linter, |lint| {
        // First, as there may be no time left later.
        if let Some(session) = session {
            session.note(edited);
        }
        let mut targets = lint.targets()?;
        let Target { cops, .. } = &targets[0];
        let config = cops.config.clone();
        targets.extend(edited.before.clone().map(|text| Target {
            path: edited.path.clone(),
            cops: cops.clone(),
            text: Some(text),
        }));
        let (reports, known) = lint.known(&targets)?;
        let mut reports = reports.into_iter();
        let now = reports.next().unwrap_or_default();
        let mut offenses = brought_in(
            now,
            edited.before.as_deref().zip(reports.next()),
            &BTreeSet::new(),
        );
        // RuboCop has editors leave these alone. The next edit may well use the variable.
        offenses.retain(|offense| {
            let defaults = config.default_section(&offense.cop);
            let mode = defaults.and_then(|options| options.get("AutoCorrect"));
            !matches!(mode, Some(Value::Str(mode)) if mode == "contextual")
        });
        let path = relative(&edited.path, &edited.root);
        let fresh = Fresh {
            path: path.clone(),
            config,
            offenses,
        };
        let title = format!("RuboCop offenses that this edit brought into {path}:");
        let text = describe(title, " when the edits are done", &[fresh], |_, line| {
            format!("line {line}")
        });
        let unchecked = not_run(&[targets[0].cops.clone()], lint.run.linter).len();
        let would_help = known.is_none() && unchecked > 0 && lint.keeps_results();
        if !would_help || session.is_some_and(|session| !session.is_first("needs-full-run")) {
            return Ok(text);
        }
        let hint = format!(
            "This hook can't run {} here before RuboCop has checked the whole project once, \
             which `rustycop` without arguments has it do. Until then it stays silent about them.",
            format::count(unchecked, "cop")
        );
        Ok(Some(
            text.into_iter()
                .chain([hint])
                .collect::<Vec<_>>()
                .join("\n"),
        ))
    })?;
    Ok(Answer { claude, user: None })
}

/// What to tell Claude when it is done with these files. RuboCop is asked too.
fn at_the_end(mut edits: Vec<Edited>, env: &Env, linter: &dyn Linter) -> Result<Answer, Stop> {
    let limit = crate::fallback::patience(env).min(WAIT);
    let until = Instant::now() + limit;
    edits.retain(|edited| exists(&edited.path));
    let mut projects: BTreeMap<String, Vec<Edited>> = BTreeMap::new();
    for edited in edits {
        projects
            .entry(edited.root.clone())
            .or_default()
            .push(edited);
    }
    let (mut texts, mut late) = (Vec::new(), Vec::new());
    for (root, edits) in projects {
        let paths = edits.iter().map(|edited| edited.path.clone()).collect();
        let text = in_project(&root, paths, env, linter, |lint| {
            let targets = lint.targets()?;
            let reports = match lint.all(&targets, until) {
                Err(Stop::Message(_)) if Instant::now() >= until => {
                    late.extend(lint.files.iter().map(|path| relative(path, &root)));
                    lint.known(&targets)?.0
                }
                reports => reports?,
            };
            let dirty = targets.iter().zip(reports);
            let dirty = dirty.filter(|(_, report)| counted(&report.offenses).next().is_some());
            let dirty: Vec<(&Target, FileReport)> = dirty.collect();
            if dirty.is_empty() {
                return Ok(None);
            }
            let before: HashMap<&str, &Arc<str>> = edits
                .iter()
                .filter_map(|edited| Some((&*edited.path, edited.before.as_ref()?)))
                .collect();
            let first = dirty.iter().filter_map(|(target, _)| {
                Some(Target {
                    text: Some((*before.get(&*target.path)?).clone()),
                    ..(*target).clone()
                })
            });
            let first: Vec<Target> = first.collect();
            let (reports, known) = lint.known(&first)?;
            let sets: Vec<_> = first.iter().map(|target| target.cops.clone()).collect();
            let unknown =
                known.map_or_else(|| not_run(&sets, lint.run.linter), |known| known.unchecked);
            let mut reports: HashMap<&str, FileReport> = first
                .iter()
                .map(|target| &*target.path)
                .zip(reports)
                .collect();
            let fresh = dirty.into_iter().map(|(target, now)| {
                let path = &*target.path;
                let before = before.get(path).map(|text| &***text);
                Fresh {
                    path: relative(path, &root),
                    config: target.cops.config.clone(),
                    offenses: brought_in(now, before.zip(reports.remove(path)), &unknown),
                }
            });
            let fresh: Vec<Fresh> = fresh.collect();
            let title = "RuboCop offenses that the edits have left:".into();
            Ok(describe(title, "", &fresh, |path, line| {
                format!("{path}:{line}")
            }))
        })?;
        texts.extend(text);
    }
    let user = (!late.is_empty()).then(|| {
        format!(
            "rustycop: RuboCop wasn't done after {}, so this check lacks its part. \
             To get it, run: rustycop {}",
            format::count(limit.as_secs() as usize, "second"),
            late.join(" ")
        )
    });
    Ok(Answer {
        claude: (!texts.is_empty()).then(|| texts.join("\n")),
        user,
    })
}

/// Lints in a project, as `rustycop` would there.
struct Lint<'a> {
    run: &'a Run<'a>,
    config: Arc<Config>,
    project: RefCell<Files<'a>>,
    request: Request,
    /// Those of the paths that RuboCop would lint.
    files: Vec<String>,
}

/// Does `work` in the project at `root`, if there is a file to lint among `paths`.
fn in_project(
    root: &str,
    paths: Vec<String>,
    env: &Env,
    linter: &dyn Linter,
    work: impl FnOnce(&Lint<'_>) -> Result<Option<String>, Stop>,
) -> Result<Option<String>, Stop> {
    let env = Env {
        cwd: root.into(),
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
    let linter = &WithGems::new(linter, &env);
    let like = version.map(|version| Like { version, linter });
    let linter: &dyn Linter = like.as_ref().map_or(linter, |like| like);
    let mut args = configured_args(&env)?;
    without_takeover(&mut args);
    let mut options = args::parse(&args)?;
    options.paths = paths;
    options.correcting = None;
    let mut run = Run {
        style: Style::for_messages(None, &env, false),
        options,
        stdin: None,
        env: &env,
        linter,
        version,
        changed: None,
        has_started: Cell::new(false),
        corrected: RefCell::default(),
        cached: Cell::default(),
        disagreement: Default::default(),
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
    let files = find_files(&mut store, run.paths(), &find)?;
    if files.is_empty() {
        return Ok(None);
    }
    let config = store.for_cwd()?;
    run.qualify_cops(&config, &mut Vec::new())?;
    let request = Request {
        ignore_directives: run.options.ignore_disable_comments,
        except: run.options.selection.except.clone(),
        ..Request::default()
    };
    let project = Files {
        store: &mut store,
        selection: run.options.selection.clone(),
        paths: run.paths(),
        by_config: HashMap::new(),
    };
    work(&Lint {
        run: &run,
        config,
        project: RefCell::new(project),
        request,
        files,
    })
}

impl Lint<'_> {
    fn targets(&self) -> Result<Vec<Target>, Stop> {
        let mut project = self.project.borrow_mut();
        let target = |path: &String| {
            Ok(Target {
                path: path.clone(),
                cops: project.cops_for(path)?,
                text: None,
            })
        };
        self.files.iter().map(target).collect()
    }

    /// What can be told without Ruby. `None` if RuboCop has yet to see the project.
    fn known(&self, targets: &[Target]) -> Result<(Vec<FileReport>, Option<Known>), Stop> {
        let mut known = None;
        let reports = collect(|listener| {
            let project = &mut *self.project.borrow_mut();
            let (config, request) = (&self.config, &self.request);
            known = self
                .run
                .lint_known(config, targets, request, project, listener)?;
            Ok(())
        })?;
        let reports = reports.into_iter().map(|(_, report)| report);
        Ok((reports.collect(), known))
    }

    /// Whether a later run knows what an earlier one has found.
    fn keeps_results(&self) -> bool {
        let is_on = self.run.options.cache;
        let is_on = is_on.unwrap_or_else(|| self.config.is_set("UseCache"));
        self.run.version.is_none() && is_on
    }

    /// Everything, with RuboCop's help where it takes that.
    fn all(&self, targets: &[Target], until: Instant) -> Result<Vec<FileReport>, Stop> {
        let project = &mut *self.project.borrow_mut();
        let run = self.run;
        let reports = run.reports(
            &self.config,
            targets,
            &self.request,
            project,
            None,
            Some(until),
        )?;
        Ok(reports.into_iter().map(|(_, report)| report).collect())
    }
}

/// `when` is for correcting. `place` words where an offense is, from a path and a line.
fn describe(
    title: String,
    when: &str,
    files: &[Fresh],
    place: impl Fn(&str, u32) -> String,
) -> Option<String> {
    let all = files.iter();
    let all = all.flat_map(|file| file.offenses.iter().map(move |offense| (file, offense)));
    let is_corrected = |(file, offense): &(&Fresh, &Offense)| {
        let options = file.config.options(&offense.cop);
        let is_on = |key| options.get(key).is_none_or(Value::is_truthy);
        let is_safe = offense.correction.as_ref().is_none_or(|fix| fix.safe);
        offense.correctable && is_safe && is_on("Safe") && is_on("SafeAutoCorrect")
    };
    let (corrected, to_fix): (Vec<_>, Vec<_>) = all.partition(is_corrected);
    if corrected.is_empty() && to_fix.is_empty() {
        return None;
    }
    let mut lines = vec![title];
    for (file, offense) in to_fix.iter().take(MOST_OFFENSES) {
        let message = offense.message.lines().next().unwrap_or_default();
        let place = place(&file.path, offense.at.start_line);
        lines.push(format!("  {place}: {}: {message}", offense.cop));
    }
    if let Some(more @ 1..) = to_fix.len().checked_sub(MOST_OFFENSES) {
        lines.push(format!("  and {more} more"));
    }
    if !corrected.is_empty() {
        let mut places: BTreeMap<&str, BTreeSet<(&str, u32)>> = BTreeMap::new();
        for (file, offense) in &corrected {
            let places = places.entry(&offense.cop).or_default();
            places.insert((&file.path, offense.at.start_line));
        }
        let cops = places.iter().take(MOST_OFFENSES).map(|(cop, places)| {
            let lines: Vec<String> = places.iter().take(3).map(|(_, n)| n.to_string()).collect();
            match files {
                // A mere number would read as a count.
                [_] if lines.len() == 1 => format!("{cop} (line {})", lines[0]),
                [_] => format!("{cop} (lines {})", lines.join(", ")),
                _ => (*cop).to_string(),
            }
        });
        let cops: Vec<String> = cops.collect();
        let mut paths: Vec<&str> = corrected.iter().map(|(file, _)| &*file.path).collect();
        paths.dedup();
        let (paths, cops) = (paths.join(" "), cops.join(", "));
        lines.push(format!(
            "  `rustycop -a {paths}` can correct these{when}: {cops}"
        ));
    }
    Some(lines.join("\n"))
}

/// The offenses of `now` that weren't there before. Lines move and counts in
/// messages change, so those don't tell offenses apart. Nobody ran the cops of
/// `unknown` before, or any if the file couldn't be read, so for those only a line that
/// wasn't there is new.
fn brought_in(
    now: FileReport,
    before: Option<(&str, FileReport)>,
    unknown: &BTreeSet<String>,
) -> Vec<Offense> {
    let mut known: HashMap<(Arc<str>, String, &str), usize> = HashMap::new();
    let mut lines: HashSet<&str> = HashSet::new();
    let is_known = |cop: &str| {
        let was_read = |(_, report): &(_, FileReport)| report.unsupported.is_none();
        before.as_ref().is_none_or(was_read) && !unknown.contains(cop)
    };
    if let Some((text, report)) = &before {
        lines.extend(text.lines().map(str::trim));
        for offense in counted(&report.offenses) {
            *known.entry(identity(offense, text)).or_default() += 1;
        }
    }
    let mut fresh: Vec<Offense> = counted(&now.offenses).cloned().collect();
    fresh.retain(|offense| {
        let identity = identity(offense, &now.text);
        if !is_known(&offense.cop) && lines.contains(identity.2) {
            return false;
        }
        match known.get_mut(&identity) {
            Some(left @ 1..) => {
                *left -= 1;
                false
            }
            _ => true,
        }
    });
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

fn identity<'t>(offense: &Offense, text: &'t str) -> (Arc<str>, String, &'t str) {
    let line = offense.at.start_line.saturating_sub(1) as usize;
    let line = text.lines().nth(line).unwrap_or_default().trim();
    let message = offense.message.chars().filter(|c| !c.is_ascii_digit());
    (offense.cop.clone(), message.collect(), line)
}
