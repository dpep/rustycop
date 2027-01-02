//! `--verify`: whether RustyCop says what the project's own RuboCop says. Runs the command
//! with each of them and compares all there is to compare, down to the corrections.

use super::args::{self, Options};
use super::lint::Linter;
use super::{Io, RUBOCOP_VERSION, Run, Stop, Style, configured_args, without_takeover};
use crate::config::{
    Config, ConfigStore, CopSet, Env, Gems, LoadOptions, Registry, Selection, locked_gems,
};
use crate::fallback::{Command, default_cache_root, work_dir};
use serde_json::{Value as Json, json};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Write};
use std::path::Path;
use std::process::Stdio;
use std::sync::Arc;
use std::time::SystemTime;

const SAME: u8 = 0;
const DIFFERENT: u8 = 1;
const INCONCLUSIVE: u8 = 2;

/// How many cops get a short command, as it takes two more runs to know that it shows
/// the difference.
const MAX_CHECKED: usize = 3;

/// Gems whose cops a report may name. Any other cop may be the project's own.
const PUBLIC_GEMS: &[&str] = &[
    "rubocop-capybara",
    "rubocop-factory_bot",
    "rubocop-graphql",
    "rubocop-i18n",
    "rubocop-minitest",
    "rubocop-performance",
    "rubocop-rails",
    "rubocop-rake",
    "rubocop-rspec",
    "rubocop-rspec_rails",
    "rubocop-sequel",
    "rubocop-thread_safety",
];

#[derive(Clone, Copy, PartialEq)]
enum Cache {
    AsItIs,
    Off,
}

/// How RuboCop alone goes about it.
#[derive(Clone, Copy, PartialEq)]
enum Order {
    /// Its answer is the same each time then, even if a cop remembers other files.
    OneByOne,
    /// As it usually does.
    InParallel,
}

/// What a run said.
struct Said {
    code: u8,
    metadata: Json,
    /// Offenses by file, as its JSON has them.
    files: BTreeMap<String, Vec<Json>>,
    /// Of cops that failed.
    errors: BTreeSet<String>,
    /// Files whose results were in the cache, if RuboCop has a part in the run.
    cached: Option<usize>,
    /// See `Summary::disagreement`.
    disagreement: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
enum Difference {
    /// An offense that only one of them reports, or reports in another way.
    Offense {
        path: String,
        theirs: Option<Json>,
        ours: Option<Json>,
    },
    File {
        path: String,
        is_theirs: bool,
    },
    Error {
        text: String,
        is_theirs: bool,
    },
    Code {
        theirs: u8,
        ours: u8,
    },
}

type Compared = Result<Vec<Difference>, String>;

struct Verify<'a> {
    /// The command line without `--verify`.
    args: Vec<String>,
    env: &'a Env,
    linter: &'a dyn Linter,
    command: Command,
    /// Whether both can list what directives disable.
    lists_suppressed: bool,
}

/// `args` are those of the command line, and `options` what they and `.rubocop` add up to.
pub(super) fn verify(
    args: &[String],
    options: &Options,
    env: &Env,
    io: &mut Io<'_>,
    linter: &dyn Linter,
) -> Result<u8, Stop> {
    let command = Command::find(env);
    let mut this = Verify {
        args: without_ours(args),
        env,
        linter,
        lists_suppressed: command.other_version().is_none(),
        command,
    };
    if let Some(why) = this.obstacle(options) {
        return give_up(&why, io);
    }
    let started = SystemTime::now();
    writeln!(io.err, "rustycop: running RuboCop without a cache ...")?;
    let mut theirs = this.theirs(&this.args, Order::OneByOne);
    if matches!(&theirs, Err(why) if why.contains("invalid option: --display-suppressed")) {
        this.lists_suppressed = false;
        theirs = this.theirs(&this.args, Order::OneByOne);
    }
    let theirs = match theirs {
        Ok(theirs) => theirs,
        Err(why) => return give_up(&why, io),
    };
    writeln!(io.err, "rustycop: running RustyCop twice ...")?;
    let mut selection = None;
    let mut disagreement = None;
    let mut run = |cache| {
        let ours = this.ours(&this.args, cache, &mut selection)?;
        let differences = compare(&theirs, &ours);
        disagreement = ours.disagreement;
        Ok((differences, ours.cached))
    };
    let (warm, cold) = (run(Cache::AsItIs), run(Cache::Off));
    let cached = warm.as_ref().map_or(None, |(_, cached)| *cached);
    let [mut warm, cold] = [warm, cold].map(|run| run.map(|(differences, _)| differences));
    let mut by_chance = BTreeSet::new();
    if let (Ok(warm), Ok([])) = (&mut warm, cold.as_deref()) {
        by_chance = this.leave_out_chance(&theirs, warm);
    }
    if let Some(file) = this.changed_since(started, &theirs) {
        return give_up(&format!("{file} changed meanwhile. Run it again."), io);
    }

    let count = |run: &Compared| run.as_ref().map_or(0, Vec::len);
    let most = count(&warm).max(count(&cold));
    let (verdict, code) = match warm.as_ref().err().or(cold.as_ref().err()) {
        _ if most > 0 => {
            let text = format!("{} from RuboCop.", plural(most, "difference"));
            (text, DIFFERENT)
        }
        Some(why) => (format!("Couldn't compare: {why}"), INCONCLUSIVE),
        None if !theirs.errors.is_empty() => {
            let errors = plural(theirs.errors.len(), "error");
            let text = format!("Couldn't compare it all: both had the same {errors} in cops.");
            (text, INCONCLUSIVE)
        }
        None if !by_chance.is_empty() => {
            let cops = plural(by_chance.len(), "cop");
            (format!("The same as RuboCop, with {cops} left out."), SAME)
        }
        None => ("The same as RuboCop.".into(), SAME),
    };
    writeln!(io.out, "{verdict}")?;
    this.print_runs(&theirs, &warm, cached, &cold, io.out)?;
    if let Some(why) = &disagreement {
        writeln!(
            io.out,
            "\nRuboCop ran every cop on all files, in RustyCop's runs too. That is right but slow, and a \
             bug in RustyCop:\n{why}"
        )?;
    }
    for cop in &by_chance {
        writeln!(
            io.out,
            "\nLeft out: {cop}. What it finds depends on the files that it saw before, also with \
             RuboCop alone, which usually\ninspects files in parallel. It is right only with \
             --cache false: see docs/custom-cops.md."
        )?;
    }
    let config = this.config(options);
    if most > 0 {
        this.print_differences(&warm, &cold, config.as_deref(), io.out)?;
    }
    let on = this.cops_on(config.as_ref(), selection);
    let found: BTreeSet<&str> = theirs.files.values().flatten().filter_map(cop_of).collect();
    let silent: Vec<&String> = on.iter().filter(|cop| !found.contains(&***cop)).collect();
    writeln!(
        io.out,
        "\nNot proven: {} of {} cops that are on found nothing, so there was nothing to compare.{}",
        silent.len(),
        on.len(),
        match options.verify_names || silent.is_empty() {
            true => "",
            false => " --verify-names lists them.",
        }
    )?;
    if options.verify_names {
        for cop in &silent {
            writeln!(io.out, "  {cop}")?;
        }
    }
    if let Some(path) = &options.verify_report {
        let runs = [("as it is", &warm), ("off", &cold)];
        let mut report = this.report(options, &theirs, &runs, config.as_deref(), silent.len());
        if let Some(why) = disagreement {
            report["no_native_cops"] = why.into();
        }
        std::fs::write(env.expand(path), format!("{report:#}\n"))
            .map_err(|error| Stop::Message(format!("Error: cannot write {path}: {error}")))?;
        writeln!(
            io.out,
            "\nWrote {path}. It has no source, messages, paths or names of your project, and nothing \
             was sent."
        )?;
    } else if most > 0 || disagreement.is_some() {
        writeln!(
            io.out,
            "\nTo report this, add --verify-report FILE. The file has no source, messages, paths or \
             names of your project,\nand nothing is sent. \
             https://github.com/dpep/rustycop/issues is the place for it."
        )?;
    }
    Ok(code)
}

fn give_up(why: &str, io: &mut Io<'_>) -> Result<u8, Stop> {
    writeln!(io.out, "Couldn't compare: {why}")?;
    Ok(INCONCLUSIVE)
}

fn without_ours(args: &[String]) -> Vec<String> {
    let mut left = Vec::new();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--" => {
                left.push(arg.clone());
                left.extend(args.by_ref().cloned());
            }
            "--verify-report" => {
                args.next();
            }
            "--verify" | "--verify-names" => {}
            arg if arg.starts_with("--verify-report=") => {}
            _ => left.push(arg.clone()),
        }
    }
    left
}

/// For commands to show, which may have it already.
const NO_CACHE: [&str; 2] = ["--cache", "false"];

/// `args` with more options, before the paths after a `--`.
fn with(args: &[String], more: &[&str]) -> Vec<String> {
    let end = args.iter().position(|arg| arg == "--");
    let (options, paths) = args.split_at(end.unwrap_or(args.len()));
    let more = more.iter().map(|arg| arg.to_string());
    let options = options.iter().cloned().chain(more);
    options.chain(paths.iter().cloned()).collect()
}

fn has_no_cache(args: &[String]) -> bool {
    args.windows(2).any(|words| words == NO_CACHE)
}

fn plural(count: usize, what: &str) -> String {
    match count {
        1 => format!("1 {what}"),
        _ => format!("{count} {what}s"),
    }
}

fn cop_of(offense: &Json) -> Option<&str> {
    offense["cop_name"].as_str()
}

/// For a shell.
fn quoted(words: &[String]) -> String {
    let is_plain = |c: char| c.is_ascii_alphanumeric() || "-_./=,:@+%".contains(c);
    let quote = |word: &String| match !word.is_empty() && word.chars().all(is_plain) {
        true => word.clone(),
        false => format!("'{}'", word.replace('\'', "'\\''")),
    };
    words.iter().map(quote).collect::<Vec<_>>().join(" ")
}

fn first_lines(text: &str) -> String {
    let lines = text.lines().filter(|line| !line.trim().is_empty());
    let lines: Vec<String> = lines.take(3).map(|line| format!("\n  {line}")).collect();
    lines.concat()
}

impl Said {
    fn read(code: u8, json: &str, err: &str) -> Option<Self> {
        let report: Json = serde_json::from_str(json).ok()?;
        let files = report["files"].as_array()?.iter().map(|file| {
            let offenses = file["offenses"].as_array().cloned();
            let path = file["path"].as_str().unwrap_or_default();
            (path.to_string(), offenses.unwrap_or_default())
        });
        let errors = err.lines().map(str::trim);
        let errors = errors.filter(|line| line.starts_with("An error occurred while "));
        Some(Self {
            code,
            metadata: report["metadata"].clone(),
            files: files.collect(),
            errors: errors.map(str::to_string).collect(),
            cached: None,
            disagreement: None,
        })
    }

    fn offenses(&self) -> usize {
        self.files.values().map(Vec::len).sum()
    }

    fn suppressed(&self) -> usize {
        let offenses = self.files.values().flatten();
        offenses.filter(|o| o["suppressed"] == true).count()
    }
}

/// What is in `these` and not in `those`, where the same may be there twice.
fn left_over(these: &[Json], those: &[Json]) -> Vec<Json> {
    let mut those: Vec<&Json> = those.iter().collect();
    let is_left = |this: &&Json| match those.iter().position(|that| that == this) {
        Some(at) => {
            those.swap_remove(at);
            false
        }
        None => true,
    };
    these.iter().filter(is_left).cloned().collect()
}

fn compare(theirs: &Said, ours: &Said) -> Vec<Difference> {
    let mut all = Vec::new();
    let paths: BTreeSet<&String> = theirs.files.keys().chain(ours.files.keys()).collect();
    for path in paths {
        let (Some(a), Some(b)) = (theirs.files.get(path), ours.files.get(path)) else {
            all.push(Difference::File {
                path: path.clone(),
                is_theirs: theirs.files.contains_key(path),
            });
            continue;
        };
        let (missing, mut extra) = (left_over(a, b), left_over(b, a));
        for theirs in missing {
            let place = |o: &Json| {
                let at = &o["location"];
                (at["start_line"].clone(), at["start_column"].clone())
            };
            let is_it =
                |ours: &Json| cop_of(ours) == cop_of(&theirs) && place(ours) == place(&theirs);
            let ours = extra.iter().position(is_it).map(|at| extra.remove(at));
            all.push(Difference::Offense {
                path: path.clone(),
                theirs: Some(theirs),
                ours,
            });
        }
        all.extend(extra.into_iter().map(|ours| Difference::Offense {
            path: path.clone(),
            theirs: None,
            ours: Some(ours),
        }));
    }
    for text in theirs.errors.symmetric_difference(&ours.errors) {
        all.push(Difference::Error {
            text: text.clone(),
            is_theirs: theirs.errors.contains(text),
        });
    }
    if theirs.code != ours.code {
        all.push(Difference::Code {
            theirs: theirs.code,
            ours: ours.code,
        });
    }
    all
}

/// Takes the cops in `varying` out of `all`, and names those that were there.
fn leave_out(varying: &[Difference], all: &mut Vec<Difference>) -> BTreeSet<String> {
    let varying: BTreeSet<&str> = varying.iter().filter_map(Difference::cop).collect();
    let is_left_out = |cop: &str| varying.contains(cop);
    let there = all.iter().filter_map(Difference::cop);
    let there: BTreeSet<String> = there
        .filter(|cop| is_left_out(cop))
        .map(str::to_string)
        .collect();
    all.retain(|difference| !difference.cop().is_some_and(is_left_out));
    // That is what comes of it.
    if matches!(all[..], [Difference::Code { .. }]) && !there.is_empty() {
        all.clear();
    }
    there
}

impl Difference {
    fn cop(&self) -> Option<&str> {
        match self {
            Self::Offense { theirs, ours, .. } => cop_of(theirs.as_ref().or(ours.as_ref())?),
            _ => None,
        }
    }

    /// The fields in which the two differ.
    fn fields(&self) -> Vec<&str> {
        let Self::Offense {
            theirs: Some(Json::Object(theirs)),
            ours: Some(Json::Object(ours)),
            ..
        } = self
        else {
            return Vec::new();
        };
        let names: BTreeSet<&String> = theirs.keys().chain(ours.keys()).collect();
        let names = names.into_iter().map(String::as_str);
        names
            .filter(|name| theirs.get(*name) != ours.get(*name))
            .collect()
    }

    fn is_suppressed(&self) -> bool {
        let Self::Offense { theirs, ours, .. } = self else {
            return false;
        };
        let mut both = theirs.iter().chain(ours);
        both.any(|offense| offense["suppressed"] == true)
    }

    fn print(&self, out: &mut dyn Write) -> io::Result<()> {
        let who = |is_theirs: bool| if is_theirs { "RuboCop" } else { "RustyCop" };
        let (path, theirs, ours) = match self {
            Self::File { path, is_theirs } => {
                return writeln!(out, "{path}: only {} looks at it", who(*is_theirs));
            }
            Self::Error { text, is_theirs } => {
                return writeln!(out, "Only with {}: {text}", who(*is_theirs));
            }
            Self::Code { theirs, ours } => {
                return writeln!(out, "Exit code {ours}, and {theirs} with RuboCop alone");
            }
            Self::Offense { path, theirs, ours } => (path, theirs, ours),
        };
        let one = theirs.as_ref().or(ours.as_ref()).unwrap_or(&Json::Null);
        let at = &one["location"];
        let (line, column) = (&at["start_line"], &at["start_column"]);
        let cop = cop_of(one).unwrap_or_default();
        write!(out, "{path}:{line}:{column}: {cop}: ")?;
        if theirs.is_none() || ours.is_none() {
            let state = match one["suppressed"] == true {
                true => ", and a directive disables it",
                false => "",
            };
            writeln!(out, "only {} reports it{state}", who(theirs.is_some()))?;
            let message = one["message"].as_str().unwrap_or_default();
            return writeln!(out, "  {message}");
        }
        writeln!(out, "another {}", self.fields().join(" and "))?;
        for (name, side) in [("RuboCop:", theirs), ("RustyCop:", ours)] {
            for field in self.fields() {
                let value = side.as_ref().map_or(&Json::Null, |side| &side[field]);
                writeln!(out, "  {name:<10}{value}")?;
            }
        }
        Ok(())
    }
}

impl Verify<'_> {
    /// Why there is nothing to compare, if so.
    fn obstacle(&self, options: &Options) -> Option<String> {
        if let Some(flag) = &options.needs_rubocop {
            return Some(format!(
                "`{flag}` leaves the whole command to RuboCop, so RustyCop has no part in it."
            ));
        }
        let writes = options.formatters.iter().any(|(_, file)| file.is_some());
        let odd = [
            (options.correcting.is_some(), "--autocorrect changes files"),
            (options.auto_gen_config, "--auto-gen-config writes a file"),
            (options.regenerate_todo, "--regenerate-todo writes a file"),
            (
                writes || options.output_path.is_some(),
                "--out writes a file",
            ),
            (options.stdin.is_some(), "--stdin can be read only once"),
            (options.no_fallback, "--no-fallback leaves cops out"),
            (options.claude_hook, "--claude-hook has its own output"),
            (options.for_rubocop, "--for-rubocop has its own output"),
            (
                options.list_target_files,
                "--list-target-files lints nothing",
            ),
            (
                options.version || options.verbose_version,
                "--version lints nothing",
            ),
            (options.show_cops.is_some(), "--show-cops lints nothing"),
            (options.explain.is_some(), "--explain lints nothing"),
            (options.docs.is_some(), "--docs lints nothing"),
            (
                options.show_docs_url.is_some(),
                "--show-docs-url lints nothing",
            ),
        ];
        let (_, why) = odd.iter().find(|(given, _)| *given)?;
        Some(format!(
            "{why}. Leave it out, also in .rubocop and $RUBOCOP_OPTS."
        ))
    }

    /// Takes out of `warm` the cops for which RuboCop has another answer in parallel too,
    /// and names them.
    fn leave_out_chance(&self, theirs: &Said, warm: &mut Vec<Difference>) -> BTreeSet<String> {
        let mut cops = warm.iter().filter_map(Difference::cop);
        if cops.all(|cop| self.linter.has(cop)) {
            return BTreeSet::new();
        }
        let usual = self.theirs(&self.args, Order::InParallel);
        usual.map_or(BTreeSet::new(), |usual| {
            leave_out(&compare(theirs, &usual), warm)
        })
    }

    /// RuboCop alone, with nothing in a cache.
    fn theirs(&self, args: &[String], order: Order) -> Result<Said, String> {
        let dir = work_dir(self.env)
            .map_err(|error| format!("cannot make a temporary directory: {error}"))?;
        let file = dir.join("report.json");
        let path = file.to_string_lossy();
        let mut process = self.command.process(self.env);
        let mut more = match order {
            Order::OneByOne => vec!["--cache", "false"],
            Order::InParallel => {
                process.env("RUBOCOP_CACHE_ROOT", &dir);
                vec!["--parallel"]
            }
        };
        more.extend(["--no-server", "--format", "json", "--out", &path]);
        more.extend(self.lists_suppressed.then_some("--display-suppressed"));
        let output = process
            .args(with(args, &more))
            .stdin(Stdio::null())
            .output();
        let report = std::fs::read_to_string(&file).unwrap_or_default();
        let _ = std::fs::remove_dir_all(&dir);
        let shown = self.command.shown();
        let output = output.map_err(|error| format!("`{shown}` cannot be run: {error}"))?;
        let err = String::from_utf8_lossy(&output.stderr);
        let code = match output.status.code() {
            Some(0) => Some(0),
            Some(1) => Some(1),
            _ => None,
        };
        code.and_then(|code| Said::read(code, &report, &err))
            .ok_or_else(|| {
                let text = format!("{err}\n{}", String::from_utf8_lossy(&output.stdout));
                format!(
                    "RuboCop failed on its own, with {}.{}\nThis says nothing about RustyCop. To \
                     repeat it:\n  {}",
                    output.status,
                    first_lines(&text),
                    self.their_command(args, false),
                )
            })
    }

    /// The same with RustyCop. Puts the cops that the command line selects in `selection`.
    fn ours(
        &self,
        args: &[String],
        cache: Cache,
        selection: &mut Option<Selection>,
    ) -> Result<Said, String> {
        let mut options = self.options(args).map_err(|stop| in_words(&stop))?;
        options.report_to_verify(self.lists_suppressed);
        if cache == Cache::Off {
            options.turn_cache_off();
        }
        let mut run = Run {
            options,
            style: Style::for_messages(None, self.env, false),
            stdin: None,
            env: self.env,
            linter: self.linter,
            version: None,
            changed: None,
            has_started: Cell::new(false),
            corrected: RefCell::default(),
            cached: Cell::default(),
            disagreement: RefCell::default(),
        };
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let result = run.start(&mut Io {
            input: &mut io::empty(),
            out: &mut out,
            err: &mut err,
            out_is_terminal: false,
            err_is_terminal: false,
        });
        let code = result.map_err(|stop| in_words(&stop))?;
        *selection = Some(run.options.selection);
        let err = String::from_utf8_lossy(&err);
        let cached = run.cached.get();
        Said::read(code, &String::from_utf8_lossy(&out), &err)
            .map(|said| Said {
                cached,
                disagreement: run.disagreement.take(),
                ..said
            })
            .ok_or_else(|| format!("RustyCop gave no result.{}", first_lines(&err)))
    }

    fn options(&self, args: &[String]) -> Result<Options, Stop> {
        let mut all = configured_args(self.env)?;
        all.extend_from_slice(args);
        without_takeover(&mut all);
        Ok(args::parse(&all)?)
    }

    /// A file that counts here and is newer than the comparison.
    fn changed_since(&self, started: SystemTime, theirs: &Said) -> Option<String> {
        let config = [".rubocop.yml", ".rubocop_todo.yml", "Gemfile.lock"];
        let config = config.iter().map(|path| path.to_string());
        let mut files = theirs.files.keys().cloned().chain(config);
        files.find(|path| {
            let modified = std::fs::metadata(self.env.expand(path)).and_then(|m| m.modified());
            modified.is_ok_and(|modified| modified > started)
        })
    }

    fn print_runs(
        &self,
        theirs: &Said,
        warm: &Compared,
        cached: Option<usize>,
        cold: &Compared,
        out: &mut dyn Write,
    ) -> io::Result<()> {
        let version = theirs.metadata["rubocop_version"].as_str();
        let suppressed = match self.lists_suppressed {
            true => format!(" ({} disabled by directives)", theirs.suppressed()),
            false => " (and maybe others that directives disable: not compared)".into(),
        };
        writeln!(
            out,
            "\nRuboCop {} alone: {}, {}{suppressed}, exit code {}",
            version.unwrap_or(RUBOCOP_VERSION),
            plural(theirs.files.len(), "file"),
            plural(theirs.offenses(), "offense"),
            theirs.code,
        )?;
        let with_cache = match cached {
            Some(0) => {
                "with its cache, which had nothing for this run and so wasn't checked".into()
            }
            Some(cached) => {
                let files = plural(cached, "file");
                format!("with its cache as it is, which had results for {files}")
            }
            None => "with its cache as it is".into(),
        };
        for (how, run) in [(&*with_cache, warm), ("without a cache", cold)] {
            let what = match run {
                Ok(differences) if differences.is_empty() => "the same".into(),
                Ok(differences) => plural(differences.len(), "difference"),
                Err(why) => why.clone(),
            };
            let version = env!("CARGO_PKG_VERSION");
            writeln!(out, "RustyCop {version} {how}: {what}")?;
        }
        Ok(())
    }

    fn print_differences(
        &self,
        warm: &Compared,
        cold: &Compared,
        config: Option<&Config>,
        out: &mut dyn Write,
    ) -> Result<(), Stop> {
        let is_cold_right = cold.as_ref().is_ok_and(Vec::is_empty);
        let (warm, cold) = (
            warm.as_deref().unwrap_or(&[]),
            cold.as_deref().unwrap_or(&[]),
        );
        let only_warm = warm.iter().filter(|difference| !cold.contains(difference));
        let all = cold.iter().map(|difference| (difference, Cache::Off));
        let all = all.chain(only_warm.map(|difference| (difference, Cache::AsItIs)));
        let mut seen: BTreeSet<(Option<&str>, bool)> = BTreeSet::new();
        for (difference, cache) in all {
            writeln!(out)?;
            difference.print(out)?;
            let is_warm = cache == Cache::AsItIs;
            if is_warm && !is_cold_right {
                writeln!(out, "  only with the cache")?;
            }
            // One pair of commands for a cop is enough to look into it.
            let is_result = matches!(difference, Difference::Code { .. }) && !seen.is_empty();
            if is_result || !seen.insert((difference.cop(), is_warm)) {
                continue;
            }
            let short = match seen.len() <= MAX_CHECKED {
                true => self.short(difference),
                false => None,
            };
            let short = short.filter(|args| self.shows(args, cache, difference));
            let args = short.as_ref().unwrap_or(&self.args);
            let suppressed = difference.is_suppressed() && self.lists_suppressed;
            writeln!(out, "  {}", self.our_command(args, cache, suppressed))?;
            writeln!(out, "  {}", self.their_command(args, suppressed))?;
        }
        if is_cold_right {
            writeln!(
                out,
                "\nOnly the run with the cache differs, so --cache false is right until this is \
                 fixed."
            )?;
            if let Some(dir) = self.cache_dir(config) {
                writeln!(out, "To empty the cache: rm -r {}", quoted(&[dir]))?;
            }
        }
        Ok(())
    }

    /// The command for the one file and cop.
    fn short(&self, difference: &Difference) -> Option<Vec<String>> {
        let Difference::Offense { path, .. } = difference else {
            return None;
        };
        let mut args = self.args.clone();
        for path in self.options(&args).ok()?.paths.iter().rev() {
            if let Some(at) = args.iter().rposition(|arg| arg == path) {
                args.remove(at);
            }
        }
        args.retain(|arg| arg != "--");
        args.extend(["--only".into(), difference.cop()?.into(), path.clone()]);
        Some(args)
    }

    /// Whether the two differ in this with `args` too.
    fn shows(&self, args: &[String], cache: Cache, difference: &Difference) -> bool {
        let Ok(ours) = self.ours(args, cache, &mut None) else {
            return false;
        };
        let theirs = self.theirs(args, Order::OneByOne);
        theirs.is_ok_and(|theirs| compare(&theirs, &ours).contains(difference))
    }

    fn our_command(&self, args: &[String], cache: Cache, suppressed: bool) -> String {
        let mut more = Vec::new();
        if cache == Cache::Off && !has_no_cache(args) {
            more.extend(NO_CACHE);
        }
        more.extend(suppressed.then_some("--display-suppressed"));
        let command = format!("rustycop {}", quoted(&with(args, &more)));
        command.trim_end().into()
    }

    fn their_command(&self, args: &[String], suppressed: bool) -> String {
        let mut more = Vec::new();
        if !has_no_cache(args) {
            more.extend(NO_CACHE);
        }
        more.extend(suppressed.then_some("--display-suppressed"));
        let (shown, args) = (self.command.shown(), quoted(&with(args, &more)));
        format!("RUSTYCOP_TAKEOVER=off {shown} {args}")
    }

    fn cache_dir(&self, config: Option<&Config>) -> Option<String> {
        let options = self.options(&self.args).ok()?;
        let configured = config.and_then(|config| config.all_cops("CacheRootDirectory"));
        let configured = configured.filter(|dir| dir.is_truthy());
        let root = match self.env.var("RUBOCOP_CACHE_ROOT") {
            Some(_) => None,
            None => options.cache_root.or(configured.map(|dir| dir.to_string())),
        };
        let root = match root {
            Some(dir) => self.env.expand(&dir),
            None => default_cache_root(self.env)?,
        };
        let dir = format!("{root}/rustycop_cache");
        Path::new(&dir).is_dir().then_some(dir)
    }

    /// The config for the working directory. Without it there is less to say, that's all.
    fn config(&self, options: &Options) -> Option<Arc<Config>> {
        let other = self.command.other_version();
        let release = other.and_then(|_| Gems::new(self.env).locked_release("rubocop", self.env));
        let load = LoadOptions {
            plugins: self.linter.plugins(),
            rubocop: release,
            ..options.load.clone()
        };
        let (config, force) = (options.config.as_deref(), options.force_default_config);
        let store = ConfigStore::new(self.env.clone(), load, config, force);
        store.ok()?.for_cwd().ok()
    }

    fn cops_on(&self, config: Option<&Arc<Config>>, selection: Option<Selection>) -> Vec<String> {
        let (Some(config), Some(selection)) = (config, selection) else {
            return Vec::new();
        };
        let set = CopSet::new(config.clone(), &selection);
        set.map_or(Vec::new(), |set| {
            set.running().map(str::to_string).collect()
        })
    }

    /// Nothing in it may tell anything of the project.
    fn report(
        &self,
        options: &Options,
        theirs: &Said,
        runs: &[(&str, &Compared)],
        config: Option<&Config>,
        silent: usize,
    ) -> Json {
        let mut customs: Vec<String> = Vec::new();
        let mut name = |cop: &str| {
            if is_public(config, cop) {
                return cop.to_string();
            }
            let known = customs.iter().position(|known| known == cop);
            let at = known.unwrap_or_else(|| {
                customs.push(cop.into());
                customs.len() - 1
            });
            format!("custom-{}", at + 1)
        };
        let side = |is_theirs: bool| if is_theirs { "missing" } else { "extra" };
        let mut describe = |difference: &Difference| match difference {
            Difference::Offense { theirs, ours, .. } => {
                let is_ours = difference.cop().is_some_and(|cop| self.linter.has(cop));
                json!({
                    "cop": difference.cop().map(&mut name),
                    "written_in": if is_ours { "Rust" } else { "Ruby" },
                    "offense": match ours.is_some() && theirs.is_some() {
                        true => "changed",
                        false => side(theirs.is_some()),
                    },
                    "fields": difference.fields(),
                    "suppressed": difference.is_suppressed(),
                })
            }
            Difference::File { is_theirs, .. } => json!({ "file": side(*is_theirs) }),
            Difference::Error { is_theirs, .. } => json!({ "error": side(*is_theirs) }),
            Difference::Code { theirs, ours } => {
                json!({ "exit_code": { "RuboCop": theirs, "RustyCop": ours } })
            }
        };
        let runs = runs.iter().map(|(cache, run)| {
            let differences = run.iter().flatten().map(&mut describe);
            let differences: Vec<Json> = differences.collect();
            json!({ "cache": cache, "failed": run.is_err(), "differences": differences })
        });
        let runs: Vec<Json> = runs.collect();
        let lock = locked_gems(self.env);
        let gems = lock.iter().flat_map(|lock| &lock.gems);
        let is_named = |gem: &str| {
            PUBLIC_GEMS.contains(&gem)
                || ["parser", "prism", "rubocop", "rubocop-ast"].contains(&gem)
        };
        let gems = gems.filter(|(gem, _)| is_named(gem));
        let gems: BTreeMap<&String, &String> =
            gems.map(|(name, gem)| (name, &gem.version)).collect();
        json!({
            "rustycop": env!("CARGO_PKG_VERSION"),
            "rubocop": theirs.metadata["rubocop_version"],
            "ruby": theirs.metadata["ruby_version"],
            "platform": format!("{}-{}", std::env::consts::ARCH, std::env::consts::OS),
            "gems": gems,
            "options": options.names(),
            "files": theirs.files.len(),
            "offenses": theirs.offenses(),
            "cops_with_nothing_to_compare": silent,
            "runs": runs,
        })
    }
}

fn in_words(stop: &Stop) -> String {
    match stop {
        Stop::HandOver(reason) => {
            format!("RustyCop leaves the whole command to RuboCop: {reason}")
        }
        Stop::Message(text) | Stop::Usage(text) => {
            format!("RustyCop failed.{}", first_lines(text))
        }
        Stop::Output(error) => format!("RustyCop failed: {error}"),
    }
}

/// Whether the cop is one that everyone can look up.
fn is_public(config: Option<&Config>, cop: &str) -> bool {
    if Registry::core().index(cop).is_some() {
        return true;
    }
    let info = config.and_then(|config| config.registry().info(cop));
    let Some(origin) = info.and_then(|info| info.origin.as_deref()) else {
        return false;
    };
    let name = Path::new(origin).file_name().and_then(|name| name.to_str());
    let release = name.and_then(|name| name.rsplit_once('-'));
    release.is_some_and(|(gem, version)| {
        PUBLIC_GEMS.contains(&gem) && version.starts_with(|c: char| c.is_ascii_digit())
    })
}

#[cfg(test)]
mod tests;
