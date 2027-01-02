//! The command line: options, which files and cops, formatters and exit codes.

mod args;
mod audit;
mod changed;
mod claude;
mod explain;
mod format;
pub(crate) mod lint;
mod notices;
mod report;
mod rubocop;
mod show_cops;
mod style;
#[cfg(test)]
mod tests;
mod todo;
mod verify;
mod write;

use crate::config::{
    Config, ConfigFiles, ConfigStore, CopSet, Env, FindOptions, Gems, LoadError, LoadOptions,
    Selection, Value, find_files, listing, relative, similar,
};
use crate::cop::Plugin;
use crate::engine::{Correcting, HandedOver};
use crate::fallback::{
    self, Command, ConfigStates, Corrections, Failed, Fallback, Known, Listener, Project, Settings,
};
use crate::versions::{Like, Version, WithGems};
use args::{Options, UsageError};
use format::{Context, Format, Formatter, Totals};
use lint::{FileReport, Linter, Native, Offense, Request, Rewrite, Target, left_to_correct};
use report::Reporter;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io::{self, BufWriter, IsTerminal, Read, Write};
use std::ops::ControlFlow;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Instant;
use style::Style;
use todo::Facts;

pub(crate) use crate::versions::REFERENCE as RUBOCOP_VERSION;

// RuboCop's exit codes.
const SUCCESS: u8 = 0;
const OFFENSES: u8 = 1;
const ERROR: u8 = 2;

/// The streams of a run, and whether someone is watching.
struct Io<'a> {
    input: &'a mut dyn Read,
    out: &'a mut dyn Write,
    err: &'a mut dyn Write,
    out_is_terminal: bool,
    err_is_terminal: bool,
}

pub fn main() -> ExitCode {
    main_with(Vec::new())
}

/// The same with more cops than the built-in ones. Their defaults apply as if
/// config had them under `plugins`.
pub fn main_with(plugins: Vec<Plugin>) -> ExitCode {
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    let env = match Env::current() {
        Ok(env) => env,
        Err(error) => {
            eprintln!(
                "rustycop: cannot read the working directory: {error}. It may have been deleted: `cd` \
                 to another."
            );
            return ERROR.into();
        }
    };
    let stdout = io::stdout();
    let mut io = Io {
        out_is_terminal: stdout.is_terminal(),
        err_is_terminal: io::stderr().is_terminal(),
        input: &mut io::stdin(),
        out: &mut BufWriter::with_capacity(1 << 16, stdout.lock()),
        err: &mut io::stderr(),
    };
    run(&args, env, &mut io, &Native::with_plugins(plugins)).into()
}

/// Why a run ends without a result.
enum Stop {
    /// Printed as it is, in red.
    Message(String),
    /// An option that could not be read.
    Usage(String),
    /// Whoever read our output has gone.
    Output(io::Error),
    /// Only RuboCop can do it, for this reason.
    HandOver(String),
}

impl From<LoadError> for Stop {
    fn from(error: LoadError) -> Self {
        match &error {
            LoadError::NeedsRuby(what) => {
                Stop::HandOver(format!("{what}, which takes Ruby to read"))
            }
            LoadError::CannotLoad(message) => {
                let message = message.strip_prefix("Error: ").unwrap_or(message);
                Stop::HandOver(message.into())
            }
            _ => Stop::Message(error.to_string()),
        }
    }
}

impl From<Failed> for Stop {
    fn from(error: Failed) -> Self {
        match error {
            Failed::Config(error) => error.into(),
            Failed::Output(error) => error.into(),
            Failed::OtherVersion(version) => Stop::HandOver(other_version(&version)),
            Failed::Misread(name) => Stop::HandOver(format!(
                "the project's RuboCop reads the config of {name} in another way than RustyCop"
            )),
            Failed::RuboCop(message) | Failed::Native(message) => {
                Stop::Message(format!("Error: {message}"))
            }
        }
    }
}

impl From<io::Error> for Stop {
    fn from(error: io::Error) -> Self {
        Stop::Output(error)
    }
}

impl From<UsageError> for Stop {
    fn from(error: UsageError) -> Self {
        match error {
            UsageError::Syntax(message) => Stop::Usage(message),
            UsageError::Semantic(message) => Stop::Message(message),
        }
    }
}

fn run(args: &[String], env: Env, io: &mut Io<'_>, linter: &dyn Linter) -> u8 {
    let started = Instant::now();
    let mut display_time = false;
    let terminals = io.out_is_terminal && io.err_is_terminal;
    let mut style = Style::for_messages(None, &env, terminals);
    // Those of `.rubocop` are for the RuboCop that asks, or of another directory.
    let is_asked = args
        .iter()
        .any(|arg| ["--for-rubocop", "--claude-hook"].contains(&arg.as_str()));
    let configured = match is_asked {
        true => Ok(Vec::new()),
        false => configured_args(&env),
    };
    let options = configured.and_then(|mut all| {
        all.extend_from_slice(args);
        without_takeover(&mut all);
        let options = args::parse(&all)?;
        match options.regenerate_todo && !options.help {
            true => Ok(args::parse(&todo::with_last_options(&all, &env)?)?),
            false => Ok(options),
        }
    });
    let result = options.and_then(|options| {
        display_time = options.display_time;
        style = Style::for_messages(options.color, &env, terminals);
        let with_gems = WithGems::new(linter, &env);
        let linter = match options.claude_hook {
            // Its project may be elsewhere.
            true => linter,
            false => &with_gems,
        };
        if options.verify && !options.help {
            return verify::verify(args, &options, &env, io, linter);
        }
        let mut run = Run {
            options,
            style,
            stdin: None,
            env: &env,
            linter,
            version: None,
            changed: None,
            has_started: Cell::new(false),
            corrected: RefCell::default(),
            cached: Cell::default(),
            disagreement: RefCell::default(),
        };
        match run.start(io) {
            Err(Stop::HandOver(reason)) if run.options.no_fallback => Err(Stop::Message(format!(
                "{}That takes RuboCop: leave out --no-fallback to run it.",
                first_line_then(&format!("Error: {reason}"), ".", "\n")
            ))),
            Err(Stop::HandOver(reason)) => {
                io.out.flush()?;
                rubocop::refuse_to_lose_cops(&reason, &run)?;
                let env = match run.options.auto_gen_config {
                    true => &todo::with_fresh_cache(&env),
                    false => &env,
                };
                let mut nowhere = io::sink();
                let err = match notices::are_unwanted(env, io.err_is_terminal) {
                    true => &mut nowhere,
                    false => &mut *io.err,
                };
                rubocop::run_instead(&reason, args, env, run.stdin.as_deref(), err)
            }
            result => result,
        }
    });
    let (code, message) = match result {
        Ok(code) => (code, String::new()),
        Err(Stop::Message(message) | Stop::HandOver(message)) => {
            (ERROR, format!("{}\n", style.red(&message)))
        }
        Err(Stop::Usage(message)) => (
            ERROR,
            format!("{message}\nFor usage information, use --help\n"),
        ),
        Err(Stop::Output(error)) if error.kind() == io::ErrorKind::BrokenPipe => return ERROR,
        Err(Stop::Output(error)) => (ERROR, format!("rustycop: cannot write: {error}\n")),
    };
    let mut finish = || {
        // Results come before what ended them.
        io.out.flush()?;
        io.err.write_all(message.as_bytes())?;
        if display_time {
            let seconds = (started.elapsed().as_secs_f64() * 1e5).round() / 1e5;
            writeln!(io.out, "Finished in {seconds} seconds")?;
        }
        io.out.flush()
    };
    match finish() {
        Ok(()) => code,
        Err(_) => ERROR,
    }
}

/// Options from `.rubocop` and `RUBOCOP_OPTS`, which the command line beats.
fn configured_args(env: &Env) -> Result<Vec<String>, Stop> {
    let mut args = Vec::new();
    let file = env.expand(".rubocop");
    if std::path::Path::new(&file).is_file() {
        let text = std::fs::read_to_string(&file).map_err(|error| {
            Stop::Message(format!("Error: cannot read the options in {file}: {error}"))
        })?;
        args = args::shell_split(&text)?;
    }
    args.extend(args::shell_split(
        env.var("RUBOCOP_OPTS").unwrap_or_default(),
    )?);
    Ok(args)
}

/// `-r rustycop/takeover` is for RuboCop, to start us.
fn without_takeover(args: &mut Vec<String>) {
    const FILE: &str = "rustycop/takeover";
    while let Some(at) = args.iter().position(|arg| arg == FILE) {
        args.drain(at.saturating_sub(1)..=at);
    }
    args.retain(|arg| *arg != format!("-r{FILE}") && *arg != format!("--require={FILE}"));
}

/// Phases for `--profile`.
struct Profile {
    started: Instant,
    last: Instant,
    phases: Vec<(&'static str, f64)>,
}

impl Profile {
    fn start() -> Self {
        let now = Instant::now();
        Self {
            started: now,
            last: now,
            phases: Vec::new(),
        }
    }

    fn phase(&mut self, name: &'static str) {
        let now = Instant::now();
        let ms = (now - self.last).as_secs_f64() * 1e3;
        self.phases.push((name, ms));
        self.last = now;
    }

    fn print(&self, files: Option<usize>, err: &mut dyn Write) -> io::Result<()> {
        let total = self.started.elapsed().as_secs_f64() * 1e3;
        for (name, ms) in self.phases.iter().chain([&("total", total)]) {
            writeln!(err, "{name:<16} {ms:>9.1} ms")?;
        }
        match files {
            Some(files) => writeln!(err, "{files} files"),
            None => Ok(()),
        }
    }
}

/// A command line to act on.
struct Run<'r> {
    options: Options,
    style: Style,
    /// What we read from it.
    stdin: Option<Vec<u8>>,
    env: &'r Env,
    linter: &'r dyn Linter,
    /// The project's RuboCop, if it isn't the reference.
    version: Option<&'static Version>,
    /// The files that `--changed` leaves, found or not.
    changed: Option<HashSet<String>>,
    /// Whether formatters have been told to start.
    has_started: Cell<bool>,
    /// What became of `stdin`, if it was corrected.
    corrected: RefCell<Option<Vec<u8>>>,
    /// Files whose results were in the cache, if RuboCop has a part in the run.
    cached: Cell<Option<usize>>,
    /// See `Summary::disagreement`.
    disagreement: RefCell<Option<String>>,
}

impl Run<'_> {
    fn start(&mut self, io: &mut Io<'_>) -> Result<u8, Stop> {
        let (env, linter) = (self.env, self.linter);
        let mut profile = Profile::start();
        let mut said = Vec::new();
        let options = &self.options;
        if options.help {
            io.out.write_all(args::help().as_bytes())?;
            return Ok(SUCCESS);
        }
        if options.claude_hook {
            return claude::hook(env, io, linter);
        }
        if let Some(flag) = &options.needs_rubocop {
            return Err(Stop::HandOver(format!("`{flag}` needs RuboCop")));
        }
        let mut revision = None;
        if !self.options.changed.is_empty() {
            let (path, given) = changed::read_values(&self.options.changed, env)?;
            self.options.paths.splice(0..0, path);
            revision = Some(given);
        }
        let options = &self.options;
        if options.version {
            notices::version(io.out)?;
            return Ok(SUCCESS);
        }
        if let Some(names) = &options.explain {
            return explain::explain(names, options, env, io, linter);
        }
        if let Some(names) = &options.docs {
            return explain::docs(names, options, env, io, linter);
        }
        if let Some(names) = &options.show_docs_url {
            return explain::show_docs_url(names, options, env, io, linter);
        }
        let command = Command::find(env);
        if let Some(version) = command.other_version() {
            let problem = other_version(version);
            if !options.no_fallback {
                return match Version::find(version) {
                    Some(version) => self.lint_as(version, io, profile),
                    None => Err(Stop::HandOver(problem)),
                };
            }
            writeln!(io.err, "rustycop: {problem}. Results may differ.")?;
        }

        let mut store = ConfigStore::new(
            env.clone(),
            LoadOptions {
                plugins: linter.plugins(),
                ..options.load.clone()
            },
            options.config.as_deref(),
            options.force_default_config,
        )?;
        warn_all(&mut store, &mut said, io.err)?;
        let config = store.for_cwd()?;
        if options.verbose_version {
            notices::verbose_version(&config, io.out)?;
            return Ok(SUCCESS);
        }
        if let Some(names) = &options.show_cops {
            show_cops::show_cops(&config, &env.cwd, names, io.out)?;
            return Ok(SUCCESS);
        }
        if !options.no_fallback
            && let Some(setting) = fallback::needs_all_of_rubocop(&config)
        {
            return Err(Stop::HandOver(format!("{setting} needs RuboCop")));
        }
        if options.parallel && !config.is_set("UseCache") {
            return Err(Stop::Message(
                "-P/--parallel uses caching to speed up execution, so combining with AllCops: \
                 UseCache: false is not allowed."
                    .into(),
            ));
        }
        if !options.selection.enable_pending && !options.selection.disable_pending {
            notices::pending_cops(&config, self.style, io.err)?;
        }
        profile.phase("config");

        if options.auto_gen_config {
            let odd = [
                (options.correcting.is_some(), "--autocorrect"),
                (options.stdin.is_some(), "--stdin"),
                (options.list_target_files, "--list-target-files"),
                (options.force_default_config, "--force-default-config"),
                (revision.is_some(), "--changed"),
                (
                    options.only_safe_correctable,
                    "--display-only-safe-correctable",
                ),
                (options.max_per_cop.is_some(), "--max-offenses-per-cop"),
                (options.report_unused_todo, "--report-unused-todo-entries"),
            ];
            if let Some((_, flag)) = odd.iter().find(|(given, _)| *given) {
                let reason = format!("`{flag}` with `--auto-gen-config` needs RuboCop");
                return Err(Stop::HandOver(reason));
            }
            todo::generate(self, io, &mut profile, &mut said)?;
            if self.options.profile {
                profile.print(None, io.err)?;
            }
            return Ok(SUCCESS);
        }

        let mut files = self.find_files(&mut store)?;
        if let Some(revision) = revision {
            let changed = changed::files(&revision, env)?;
            files.retain(|file| changed.contains(file));
            self.changed = Some(changed);
        }
        warn_all(&mut store, &mut said, io.err)?;
        profile.phase("find files");
        let options = &self.options;
        if options.list_target_files {
            if !options.no_fallback && fallback::has_ruby_code(&config, linter) {
                let reason = "an extension may add files to the list";
                return Err(Stop::HandOver(reason.into()));
            }
            for file in &files {
                writeln!(io.out, "{}", relative(file, &env.cwd))?;
            }
            return Ok(SUCCESS);
        }
        let count = files.len();
        let audit = match options.report_unused_todo {
            true => Some(audit::prepare(self, &config)?),
            false => None,
        };
        let mut passes = self.check(io, &mut store, files, None, &mut profile, &mut said)?;
        if let Some(audit) = audit {
            passes &= audit::report(audit, self, io.err)?;
            profile.phase("audit");
        }
        notices::suggest_extensions(&self.options, &config, env, io)?;
        if self.options.profile {
            profile.print(Some(count), io.err)?;
        }
        Ok(if passes { SUCCESS } else { OFFENSES })
    }

    /// A run for a project on another RuboCop. Ours are the cops that hold for it,
    /// the cache and the formats; the rest is its own. Where that is not enough
    /// it gets the whole command, which is no loss as long as nothing is printed.
    fn lint_as(
        &mut self,
        version: &'static Version,
        io: &mut Io<'_>,
        mut profile: Profile,
    ) -> Result<u8, Stop> {
        let linter = Like {
            version,
            linter: self.linter,
        };
        let mut run = Run {
            options: self.options.clone(),
            style: self.style,
            stdin: None,
            env: self.env,
            linter: &linter,
            version: Some(version),
            changed: None,
            has_started: Cell::new(false),
            corrected: RefCell::default(),
            cached: Cell::default(),
            disagreement: RefCell::default(),
        };
        let result = run.lint_with(version, io, &mut profile);
        self.stdin = run.stdin.take();
        self.cached.set(run.cached.get());
        self.disagreement.swap(&run.disagreement);
        match result {
            Err(Stop::Message(message)) if !run.has_started.get() => {
                let problem = message
                    .lines()
                    .take(2)
                    .map(str::trim)
                    .collect::<Vec<_>>()
                    .join(" ");
                let number = version.number;
                Err(Stop::HandOver(format!(
                    "the project has RuboCop {number}, and here it ends with \"{problem}\""
                )))
            }
            result => result,
        }
    }

    fn lint_with(
        &mut self,
        version: &Version,
        io: &mut Io<'_>,
        profile: &mut Profile,
    ) -> Result<u8, Stop> {
        let (env, options) = (self.env, &self.options);
        let hand_over = |what: &str| {
            let number = version.number;
            let reason = format!("the project has RuboCop {number}, and {what}");
            Err(Stop::HandOver(reason))
        };
        if let Some(name) = options.that_may_differ() {
            return hand_over(&format!(
                "RustyCop knows `--{name}` of {RUBOCOP_VERSION} only"
            ));
        }
        let Some(gem) = Gems::new(env).locked_release("rubocop", env) else {
            return hand_over("RustyCop can't find that release");
        };
        let load = LoadOptions {
            plugins: self.linter.plugins(),
            rubocop: Some(gem),
            ..options.load.clone()
        };
        let mut store = ConfigStore::new(env.clone(), load, options.config.as_deref(), false)?;
        let config = store.for_cwd()?;
        if let Some(setting) = fallback::needs_all_of_rubocop(&config) {
            return hand_over(&format!("{setting} needs it"));
        }
        if options.parallel && !config.is_set("UseCache") {
            return hand_over("rejects `--parallel` without a cache");
        }
        let default = config.all_cops("DefaultFormatter");
        let default = default.map_or("progress".into(), Value::to_string);
        let formats = options.formatters.iter().map(|(name, _)| name);
        let formats = formats.chain(options.formatters.is_empty().then_some(&default));
        for name in formats.map(|name| Format::full_name(name)) {
            // `lint_as` chose the cops by the options alone.
            let is_late = name == "json" && options.formatters.is_empty();
            let is_same =
                version.has_same_format(name) || name == "json" && version.has_plain_json();
            if is_late || !is_same {
                return hand_over(&format!("its format \"{name}\" may differ"));
            }
        }
        profile.phase("config");
        let files = self.find_files(&mut store)?;
        profile.phase("find files");
        let count = files.len();
        let passes = self.check(io, &mut store, files, None, profile, &mut Vec::new())?;
        notices::suggest_extensions(&self.options, &config, env, io)?;
        if self.options.profile {
            profile.print(Some(count), io.err)?;
        }
        Ok(if passes { SUCCESS } else { OFFENSES })
    }

    /// The paths to lint, as given.
    fn paths(&self) -> &[String] {
        match &self.options.stdin {
            Some(path) => std::slice::from_ref(path),
            None => &self.options.paths,
        }
    }

    fn find_files(&self, store: &mut ConfigStore) -> Result<Vec<String>, LoadError> {
        let options = &self.options;
        let find = FindOptions {
            force_exclusion: options.force_exclusion,
            only_recognized: options.only_recognized,
            stdin: options.stdin.is_some(),
            newest_first: options.fail_fast,
        };
        find_files(store, self.paths(), &find)
    }

    /// Lints the files and prints what it finds. `Ok(false)` if the run fails.
    /// `todo` is for a todo file: the config files that count from here on, and
    /// where to note what the file takes.
    fn check(
        &mut self,
        io: &mut Io<'_>,
        store: &mut ConfigStore,
        files: Vec<String>,
        mut todo: Option<(&ConfigFiles, &mut Facts)>,
        profile: &mut Profile,
        said: &mut Vec<String>,
    ) -> Result<bool, Stop> {
        let (env, linter) = (self.env, self.linter);
        let config = store.for_cwd()?;
        let mut states = None;
        if let Some((late, _)) = &todo {
            let first = store.files();
            states = Some(ConfigStates {
                first,
                late: (*late).clone(),
                loaded_first: store.change_files((*late).clone()),
            });
        }
        if !files.is_empty() {
            let mut warnings = Vec::new();
            self.qualify_cops(&config, &mut warnings)?;
            if let (Some(version), false) = (self.version, warnings.is_empty()) {
                return Err(Stop::HandOver(other_version(version.number)));
            }
            io.err.write_all(&warnings)?;
        }
        if self.options.stdin.is_some() {
            let mut source = Vec::new();
            io.input.read_to_end(&mut source)?;
            self.stdin = Some(source);
        }
        let options = &self.options;
        let paths = self.paths();
        let mut project = Files {
            store,
            selection: options.selection.clone(),
            paths,
            by_config: HashMap::new(),
        };
        let sets: Result<Vec<_>, _> = files.iter().map(|file| project.cops_for(file)).collect();
        let sets = sets?;
        if self.version.is_none() {
            warn_all(project.store, said, io.err)?;
        }
        let lacking = not_run(&sets, linter);
        let needs_ruby = fallback::has_ruby_code(&config, linter)
            || sets
                .iter()
                .any(|set| fallback::has_ruby_code(&set.config, linter));
        let targets: Vec<Target> = files
            .into_iter()
            .zip(sets)
            .map(|(path, cops)| Target {
                path,
                cops,
                text: None,
            })
            .collect();
        profile.phase("choose cops");

        let request = Request {
            stdin: self.stdin.clone(),
            ignore_directives: options.ignore_disable_comments,
            check_directives: options.selection.only.is_none(),
            except: options.selection.except.clone(),
            correcting: options.correcting,
            is_alone: false,
        };
        let facts = todo.as_mut().map(|(_, facts)| &mut **facts);
        let mut summary = None;
        let needs_rubocop = needs_ruby || !lacking.is_empty() || self.version.is_some();
        let mut purpose = needs_rubocop.then(|| notices::purpose(&lacking));
        // Kept until it is known that we can do without RuboCop: another version of
        // it may take over the whole run, which has to be before any output.
        let mut reports = Vec::new();
        let mut linted = Ok(());
        if purpose.is_none() && !options.no_fallback {
            linted = linter.lint(&targets, &alone(&request), &mut |index, mut report| {
                if options.correcting.is_some() {
                    // Its corrections count too.
                    let may_lack_cops = targets[index].cops.config.may_have_unknown_cops();
                    report.judge_directives(&|cop| linter.has(cop), may_lack_cops);
                }
                let path = env.smart(&targets[index].path);
                purpose = notices::left_to_rubocop(&report, options.correcting, &path);
                reports.push((index, report));
                match purpose {
                    Some(_) => ControlFlow::Break(()),
                    None => ControlFlow::Continue(()),
                }
            });
        }
        // What nobody checks, and whether any of it is known without Ruby.
        let open = RefCell::new((lacking.clone(), None));
        let passes = if !options.no_fallback
            && let Some(purpose) = purpose
        {
            let settings = Settings {
                purpose,
                states,
                ..self.settings(&config, &request)
            };
            let mut fallback = Fallback::new(settings, &targets, linter);
            if self.version.is_some() {
                let notice = fallback.meet(&mut project)?;
                io.err.write_all(notice.as_bytes())?;
                said.push(notice);
            }
            let lint = |listener: Listener<'_>| {
                summary = Some(fallback.lint(&targets, &mut project, listener)?);
                Ok(())
            };
            open.borrow_mut().0.clear();
            self.inspect(&config, io, said, &open, facts, lint)?
        } else if options.no_fallback && options.correcting.is_none() && facts.is_none() {
            let lint = |listener: Listener<'_>| {
                let known = self.lint_known(&config, &targets, &request, &mut project, listener)?;
                let unchecked = known.as_ref().map(|known| known.unchecked.clone());
                *open.borrow_mut() = (unchecked.unwrap_or_else(|| lacking.clone()), known);
                Ok(())
            };
            self.inspect(&config, io, said, &open, None, lint)?
        } else {
            if facts.is_some() && (needs_ruby || !lacking.is_empty()) {
                return Err(Stop::HandOver(notices::purpose(&lacking)));
            }
            let lint = |listener: Listener<'_>| {
                if options.no_fallback {
                    return self.lint_natively(&targets, &request, listener);
                }
                (listener.started)(targets.len(), &Corrections::new())?;
                let mut reports = reports.into_iter();
                let end = reports.try_for_each(|(index, mut report)| {
                    let target = &targets[index];
                    self.judge_directives(target, &mut report);
                    (listener.each)(target, report)
                });
                if end.is_break() {
                    return Ok(());
                }
                linted.map_err(|message| Stop::Message(format!("Error: {message}")))
            };
            self.inspect(&config, io, said, &open, facts, lint)?
        };
        profile.phase("lint and report");
        if options.correcting.is_some() {
            self.print_corrected_source(io)?;
        }
        match &summary {
            Some(summary) => {
                self.cached.set(Some(summary.cached));
                self.disagreement
                    .replace(summary.disagreement().map(str::to_string));
                let tells = !notices::are_unwanted(env, io.err_is_terminal);
                notices::fallback(summary, env, said, tells, options.profile, io.err)?
            }
            None => {
                let (unchecked, known) = open.into_inner();
                notices::not_run(&unchecked, known.as_ref().map(|k| k.files), io.err)?;
                match &known {
                    Some(known) => notices::unconfirmed(&known.unconfirmed, io.err)?,
                    None if needs_ruby => notices::not_loaded(&config, io.err)?,
                    None => {}
                }
            }
        }
        Ok(passes)
    }

    fn settings<'a>(&'a self, config: &'a Config, request: &'a Request) -> Settings<'a> {
        Settings {
            env: self.env,
            config,
            command: Command::find(self.env),
            purpose: String::new(),
            options: self.options.for_rubocop(),
            given: self.options.rubocops_keys(),
            parallel: self.options.may_be_parallel(),
            paths: self.paths(),
            changed: self.changed.as_ref(),
            cache: self.options.cache,
            cache_root: self.options.cache_root.as_deref(),
            request,
            states: None,
            until: None,
            version: self.version,
            colors: self.style.enabled,
        }
    }

    /// Lints without printing anything, with RuboCop's help where it takes that. If RuboCop
    /// isn't done at `until`, that is an error.
    fn reports(
        &self,
        config: &Config,
        targets: &[Target],
        request: &Request,
        project: &mut dyn Project,
        states: Option<ConfigStates>,
        until: Option<Instant>,
    ) -> Result<Vec<(Target, FileReport)>, Stop> {
        if let Some(setting) = fallback::needs_all_of_rubocop(config) {
            return Err(Stop::HandOver(format!("{setting} needs RuboCop")));
        }
        let sets: Vec<_> = targets.iter().map(|target| target.cops.clone()).collect();
        let lacking = not_run(&sets, self.linter);
        let has_ruby_code = |config: &Config| fallback::has_ruby_code(config, self.linter);
        let needs_rubocop = self.version.is_some()
            || !lacking.is_empty()
            || has_ruby_code(config)
            || sets.iter().any(|set| has_ruby_code(&set.config));
        let mut purpose = notices::purpose(&lacking);
        if !needs_rubocop {
            let reports = collect(|listener| self.lint_natively(targets, request, listener))?;
            let left = reports.iter().find_map(|(target, report)| {
                notices::left_to_rubocop(report, None, &self.env.smart(&target.path))
            });
            match left {
                None => return Ok(reports),
                Some(left) => purpose = left,
            }
        }
        let settings = Settings {
            purpose,
            states,
            until,
            ..self.settings(config, request)
        };
        let mut fallback = Fallback::new(settings, targets, self.linter);
        if self.version.is_some() {
            fallback.meet(project)?;
        }
        collect(|listener| {
            fallback.lint(targets, project, listener)?;
            Ok(())
        })
    }

    /// Lints without Ruby, with what is known of RuboCop's part. `None` if nothing is,
    /// and our linter ran alone.
    fn lint_known(
        &self,
        config: &Config,
        targets: &[Target],
        request: &Request,
        project: &mut dyn Project,
        listener: Listener<'_>,
    ) -> Result<Option<Known>, Stop> {
        let Listener { started, each } = listener;
        let listener = Listener { started, each };
        let fallback = Fallback::new(self.settings(config, request), targets, self.linter);
        let known = fallback.lint_known(targets, project, listener)?;
        if known.is_none() {
            self.lint_natively(targets, request, Listener { started, each })?;
        }
        Ok(known)
    }

    fn lint_natively(
        &self,
        targets: &[Target],
        request: &Request,
        listener: Listener<'_>,
    ) -> Result<(), Stop> {
        (listener.started)(targets.len(), &Corrections::new())?;
        let mut each = |index: usize, mut report: FileReport| {
            let target = &targets[index];
            self.judge_directives(target, &mut report);
            if self.options.for_rubocop {
                fallback::fail_for_leaving(&mut report, &target.path);
            } else {
                let on = std::mem::take(&mut report.switched_on).into_iter();
                report.handed_over.extend(on.map(|cop| HandedOver {
                    cop: cop.into(),
                    reason: "a directive switches it on".into(),
                }));
            }
            (listener.each)(target, report)
        };
        let result = self.linter.lint(targets, &alone(request), &mut each);
        result.map_err(|message| Stop::Message(format!("Error: {message}")))
    }

    /// For a file that only our linter has seen.
    fn judge_directives(&self, target: &Target, report: &mut FileReport) {
        let may_lack_cops = target.cops.config.may_have_unknown_cops();
        report.judge_directives(&|cop| self.linter.has(cop), may_lack_cops);
    }

    /// Replaces the names given to `--only` and `--except` with full ones.
    fn qualify_cops(&mut self, config: &Config, err: &mut dyn Write) -> Result<(), Stop> {
        let registry = config.registry();
        let Selection { only, except, .. } = &mut self.options.selection;
        for (option, names) in [("only", only.as_mut()), ("except", Some(except))] {
            for name in names.into_iter().flatten() {
                let qualified = registry
                    .qualify(name, &format!("--{option} option"), true)
                    .map_err(|message| Stop::Message(format!("Error: {message}")))?;
                for warning in qualified.warnings {
                    writeln!(err, "{warning}")?;
                }
                *name = qualified.name;
            }
        }
        let selection = &self.options.selection;
        for name in selection.only.iter().flatten().chain(&selection.except) {
            let is_known = registry.index(name).is_some()
                || registry.is_department(name)
                || ["Syntax", "Lint/Syntax"].contains(&name.as_str())
                || config.may_have_unknown_cops();
            if !is_known {
                let message = format!("Unrecognized cop or department: {name}.");
                return Err(Stop::Message(explain::with_advice(message, name, config)));
            }
        }
        Ok(())
    }

    /// Prints what `lint` finds. `Ok(false)` if the run fails.
    fn inspect(
        &self,
        config: &Config,
        io: &mut Io<'_>,
        said: &mut Vec<String>,
        open: &RefCell<(BTreeSet<String>, Option<Known>)>,
        facts: Option<&mut Facts>,
        lint: impl FnOnce(Listener<'_>) -> Result<(), Stop>,
    ) -> Result<bool, Stop> {
        let (options, env) = (&self.options, self.env);
        let outputs = self.outputs(env, config, io)?;
        let mut reporter = Reporter::new(options, config);
        let mut passes = true;
        let mut by_cop: BTreeMap<String, usize> = BTreeMap::new();
        let mut inspected = 0;
        let (mut errors, mut warnings) = (Vec::new(), Vec::new());
        let mut unsupported = Vec::new();
        let (mut unwritten, mut uncorrected) = (Vec::new(), Vec::new());
        let mut handed_over: BTreeMap<Arc<str>, Vec<String>> = BTreeMap::new();
        let mut written: io::Result<()> = Ok(());
        let printer = RefCell::new((outputs, self.stream(io)));
        let print = |step: &dyn Fn(&mut Formatter<'_>) -> std::fmt::Result| {
            let (outputs, stream) = &mut *printer.borrow_mut();
            let mut outputs = outputs.iter_mut();
            outputs.try_for_each(|output| output.write(*stream, step))
        };
        let facts = RefCell::new(facts);
        let result = lint(Listener {
            started: &mut |files, corrections| {
                self.has_started.set(true);
                if let Some(facts) = &mut *facts.borrow_mut() {
                    facts.corrections = corrections.clone();
                }
                print(&|f| f.started(files, corrections))
            },
            each: &mut |target, mut report| {
                inspected += 1;
                warnings.append(&mut report.warnings);
                let reason = report.unsupported.take();
                if let Some(reason) = &reason {
                    unsupported.push(format!("{}: {reason}", env.smart(&target.path)));
                }
                for left in std::mem::take(&mut report.handed_over) {
                    let file = format!("{}: {}", env.smart(&target.path), left.reason);
                    handed_over.entry(left.cop).or_default().push(file);
                }
                if options.no_fallback
                    && let Some(reason) = not_corrected(&report, options.correcting)
                {
                    uncorrected.push(format!("{}: {reason}", env.smart(&target.path)));
                }
                let rewrite = report.rewrite.take();
                let error = rewrite.and_then(|rewrite| self.rewrite(target, rewrite).err());
                let is_written = error.is_none();
                if let Some(error) = error {
                    report = FileReport {
                        errors: vec![error.clone()],
                        ..FileReport::default()
                    };
                    unwritten.push(error);
                }
                let allowed = std::mem::take(&mut report.allowed);
                let (file, file_passes) = reporter.file(&target.path, &target.cops, report);
                passes &= file_passes;
                for offense in file.offenses.iter().filter(|o| is_left(o)) {
                    *by_cop.entry(offense.cop.to_string()).or_default() += 1;
                }
                if let Some(facts) = &mut *facts.borrow_mut() {
                    facts.add(&file, &allowed, reason.as_deref(), env);
                    if facts.missing.is_some() {
                        return ControlFlow::Break(());
                    }
                }
                written = print(&|f| f.file(&file));
                if is_written {
                    errors.extend(file.errors);
                }
                match written.is_err() || (options.fail_fast && !file_passes) {
                    true => ControlFlow::Break(()),
                    false => ControlFlow::Continue(()),
                }
            },
        });
        written?;
        if let Some(reason) = facts.into_inner().and_then(|facts| facts.missing.take()) {
            return Err(Stop::HandOver(reason));
        }
        if self.has_started.get() {
            let totals = Totals {
                inspected: inspected - unsupported.len(),
                not_run: open.borrow().0.iter().cloned().collect(),
            };
            print(&|f| f.finished(&totals))?;
        }
        for output in &mut printer.into_inner().0 {
            errors.extend(output.formatter.take_unprinted());
        }
        result?;
        io.out.flush()?;
        if let Some(left_out) = reporter.left_out() {
            writeln!(io.err, "{}", self.style.yellow(&left_out))?;
        }
        for warning in warnings {
            writeln!(io.err, "{warning}")?;
            said.push(warning);
        }
        notices::errors(&errors, self.style, io.err)?;
        notices::unsupported(&unsupported, self.style, io.err)?;
        for error in &unwritten {
            writeln!(io.err, "{}", self.style.red(&format!("Error: {error}")))?;
        }
        notices::handed_over(&handed_over, io.err)?;
        notices::uncorrected(&uncorrected, io.err)?;
        let is_quiet = ["q", "quiet"].contains(&options.last_format().unwrap_or_default());
        let is_for_reading = !is_quiet && !options.auto_gen_config;
        if io.err_is_terminal && env.var("CI").is_none() && is_for_reading {
            notices::how_to_learn_more(&by_cop, io.err)?;
        }
        Ok(passes && errors.is_empty() && unsupported.is_empty() && unwritten.is_empty())
    }

    fn rewrite(&self, target: &Target, rewrite: Rewrite) -> Result<(), String> {
        if self.stdin.is_some() {
            *self.corrected.borrow_mut() = Some(rewrite.new);
            return Ok(());
        }
        write::correct(&target.path, &rewrite.original, &rewrite.new)
    }

    /// RuboCop's `maybe_print_corrected_source`.
    fn print_corrected_source(&self, io: &mut Io<'_>) -> io::Result<()> {
        const FOR_TOOLS: [&str; 8] = ["h", "html", "j", "json", "ju", "junit", "sa", "sarif"];
        let Some(source) = &self.stdin else {
            return Ok(());
        };
        if self
            .options
            .last_format()
            .is_some_and(|name| FOR_TOOLS.contains(&name))
        {
            return Ok(());
        }
        writeln!(self.stream(io), "{}", "=".repeat(20))?;
        let corrected = self.corrected.borrow();
        io.out.write_all(corrected.as_ref().unwrap_or(source))
    }

    /// Where results go unless a formatter has its own file.
    fn stream<'a>(&self, io: &'a mut Io<'_>) -> &'a mut dyn Write {
        if self.options.stderr {
            &mut *io.err
        } else {
            &mut *io.out
        }
    }

    fn outputs<'a>(
        &self,
        env: &'a Env,
        config: &'a Config,
        io: &Io<'_>,
    ) -> Result<Vec<Output<'a>>, Stop> {
        let options = &self.options;
        let mut formatters = options.formatters.clone();
        if formatters.is_empty() {
            let name = config.all_cops("DefaultFormatter");
            let name = name.filter(|name| name.is_truthy());
            let name = match options.auto_gen_config {
                true => "autogenconf".into(),
                false => name.map_or("progress".into(), Value::to_string),
            };
            formatters.push((name, options.output_path.clone()));
        }
        let stream_is_watched = match options.stderr {
            true => io.err_is_terminal,
            false => io.out_is_terminal,
        };
        let mut outputs = Vec::new();
        for (name, path) in formatters {
            let Some(format) = Format::from_name(&name).map_err(Stop::Message)? else {
                return Err(Stop::HandOver(format!("the format `{name}` needs RuboCop")));
            };
            let is_watched = path.is_none() && stream_is_watched;
            let context = Context {
                env,
                config,
                fail_level: report::fail_level(options, config),
                style: self.style.for_output(options.color, is_watched),
                links: options.display_style_guide,
                is_safe: options.correcting == Some(Correcting::Safe),
                version: self
                    .version
                    .map_or(RUBOCOP_VERSION, |version| version.number),
                json_is_plain: self.version.is_some_and(Version::has_plain_json),
            };
            outputs.push(Output {
                formatter: Formatter::new(format, context),
                file: path.map(|path| create(&env.expand(&path))).transpose()?,
                is_watched,
            });
        }
        Ok(outputs)
    }
}

/// The reports that `lint` gives.
fn collect(
    lint: impl FnOnce(Listener<'_>) -> Result<(), Stop>,
) -> Result<Vec<(Target, FileReport)>, Stop> {
    let mut reports = Vec::new();
    lint(Listener {
        started: &mut |_, _| Ok(()),
        each: &mut |target, report| {
            reports.push((target.clone(), report));
            ControlFlow::Continue(())
        },
    })?;
    Ok(reports)
}

/// A formatter and where it writes: a file, or the run's stream.
struct Output<'a> {
    formatter: Formatter<'a>,
    file: Option<std::fs::File>,
    is_watched: bool,
}

impl Output<'_> {
    fn write(
        &mut self,
        stream: &mut dyn Write,
        step: impl FnOnce(&mut Formatter<'_>) -> std::fmt::Result,
    ) -> io::Result<()> {
        step(&mut self.formatter).map_err(io::Error::other)?;
        let text = self.formatter.take();
        match &mut self.file {
            Some(file) => file.write_all(text.as_bytes()),
            None => {
                stream.write_all(text.as_bytes())?;
                match self.is_watched {
                    true => stream.flush(),
                    false => Ok(()),
                }
            }
        }
    }
}

fn create(path: &str) -> Result<std::fs::File, Stop> {
    let parent = std::path::Path::new(path).parent();
    parent
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| std::fs::File::create(path))
        .map_err(|error| {
            Stop::Message(format!(
                "Error: cannot write to {path}, which --out names: {error}"
            ))
        })
}

/// For when nobody but our linter looks at the files.
fn alone(request: &Request) -> Request {
    Request {
        is_alone: true,
        ..request.clone()
    }
}

/// Prints what loading config brought up, and adds it to `said`.
fn warn_all(
    store: &mut ConfigStore,
    said: &mut Vec<String>,
    err: &mut dyn Write,
) -> io::Result<()> {
    for warning in store.take_warnings() {
        writeln!(err, "{warning}")?;
        said.push(warning);
    }
    Ok(())
}

/// Why RuboCop would have to correct the file, if so.
fn not_corrected(report: &FileReport, correcting: Option<Correcting>) -> Option<String> {
    let left = report.left.clone();
    left.or_else(|| left_to_correct(&report.offenses, correcting?))
}

/// Whether the offense is still in the file, and counts.
fn is_left(offense: &Offense) -> bool {
    offense.suppressed.is_none() && offense.corrected.is_none()
}

/// The files and configs of a run.
struct Files<'a> {
    store: &'a mut ConfigStore,
    selection: Selection,
    paths: &'a [String],
    by_config: HashMap<*const Config, Arc<CopSet>>,
}

impl fallback::Project for Files<'_> {
    /// Files under one config share a set.
    fn cops_for(&mut self, file: &str) -> Result<Arc<CopSet>, LoadError> {
        let config = self.store.for_file(file)?;
        if let Some(set) = self.by_config.get(&Arc::as_ptr(&config)) {
            return Ok(set.clone());
        }
        config.check_parser_engine()?;
        let set = Arc::new(CopSet::new(config.clone(), &self.selection)?);
        self.by_config.insert(Arc::as_ptr(&config), set.clone());
        Ok(set)
    }

    fn listing(&mut self) -> Vec<String> {
        // Targets were found with the same config, so it loads.
        listing(self.store, self.paths).unwrap_or_default()
    }
}

/// `text` with something after its first line, and something at its end.
fn first_line_then(text: &str, after: &str, end: &str) -> String {
    let (first, rest) = text.split_once('\n').unwrap_or((text, ""));
    match rest {
        "" => format!("{first}{after}{end}"),
        rest => format!("{first}{after}\n{rest}{end}"),
    }
}

fn other_version(version: &str) -> String {
    format!(
        "the project has RuboCop {version}, and RustyCop matches {} only",
        RUBOCOP_VERSION
    )
}

/// Cops that are on for some config and that `linter` lacks.
fn not_run(sets: &[Arc<CopSet>], linter: &dyn Linter) -> BTreeSet<String> {
    let mut seen = std::collections::HashSet::new();
    let distinct = sets.iter().filter(|set| seen.insert(Arc::as_ptr(set)));
    distinct
        .flat_map(|set| set.running())
        .filter(|cop| !linter.has(cop))
        .map(str::to_string)
        .collect()
}

/// The name that `name` may be a typo of.
fn similar_to(name: &str, names: &[String]) -> Option<String> {
    let names = names.iter().map(String::as_str);
    similar(name, names).first().map(|name| name.to_string())
}

fn with_hint(message: String, similar: &[&str]) -> String {
    match similar.is_empty() {
        true => message,
        false => format!("{message}\nDid you mean? {}", similar.join(", ")),
    }
}
