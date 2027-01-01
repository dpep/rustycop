//! The command line: options, which files and cops, formatters and exit codes.

mod args;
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

use crate::config::{
    Config, ConfigStore, CopSet, Env, FindOptions, LoadError, LoadOptions, Selection, Value,
    find_files, listing, relative, similar,
};
use crate::cop::Plugin;
use crate::fallback::{self, Command, Corrections, Failed, Fallback, Listener, Project, Settings};
use args::{Options, UsageError};
use format::{Context, Format, Formatter, Totals};
use lint::{FileReport, Linter, Native, Request, Target};
use report::Reporter;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::{self, BufWriter, IsTerminal, Read, Write};
use std::ops::ControlFlow;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Instant;
use style::Style;

pub(crate) use format::RUBOCOP_VERSION;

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
    let options = configured_args(&env).and_then(|mut all| {
        all.extend_from_slice(args);
        Ok(args::parse(&all)?)
    });
    let result = options.and_then(|options| {
        display_time = options.display_time;
        style = Style::for_messages(options.color, &env, terminals);
        let mut run = Run {
            options,
            style,
            stdin: None,
        };
        match run.start(&env, io, linter) {
            Err(Stop::HandOver(reason)) if run.options.no_fallback => Err(Stop::Message(format!(
                "{}That takes RuboCop: leave out --no-fallback to run it.",
                first_line_then(&format!("Error: {reason}"), ".", "\n")
            ))),
            Err(Stop::HandOver(reason)) => {
                io.out.flush()?;
                rubocop::run_instead(&reason, args, &env, run.stdin.as_deref(), io.err)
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

    fn print(&self, files: usize, err: &mut dyn Write) -> io::Result<()> {
        let total = self.started.elapsed().as_secs_f64() * 1e3;
        for (name, ms) in self.phases.iter().chain([&("total", total)]) {
            writeln!(err, "{name:<16} {ms:>9.1} ms")?;
        }
        writeln!(err, "{files} files")
    }
}

struct Run {
    options: Options,
    style: Style,
    /// What we read from it.
    stdin: Option<Vec<u8>>,
}

impl Run {
    fn start(&mut self, env: &Env, io: &mut Io<'_>, linter: &dyn Linter) -> Result<u8, Stop> {
        let mut profile = Profile::start();
        let mut said = Vec::new();
        let options = &self.options;
        if options.help {
            io.out.write_all(args::help().as_bytes())?;
            return Ok(SUCCESS);
        }
        if let Some(flag) = &options.needs_rubocop {
            return Err(Stop::HandOver(format!("`{flag}` needs RuboCop")));
        }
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
                return Err(Stop::HandOver(problem));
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

        let paths = match &options.stdin {
            Some(path) => std::slice::from_ref(path),
            None => &options.paths[..],
        };
        let find = FindOptions {
            force_exclusion: options.force_exclusion,
            only_recognized: options.only_recognized,
            stdin: options.stdin.is_some(),
            newest_first: options.fail_fast,
        };
        let files = find_files(&mut store, paths, &find)?;
        warn_all(&mut store, &mut said, io.err)?;
        profile.phase("find files");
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

        if !files.is_empty() {
            self.qualify_cops(&config, io.err)?;
        }
        let options = &self.options;
        let paths = match &options.stdin {
            Some(path) => std::slice::from_ref(path),
            None => &options.paths[..],
        };
        let mut project = Files {
            store: &mut store,
            selection: options.selection.clone(),
            paths,
            by_config: HashMap::new(),
        };
        let sets: Result<Vec<_>, _> = files.iter().map(|file| project.cops_for(file)).collect();
        let sets = sets?;
        warn_all(project.store, &mut said, io.err)?;
        let lacking = not_run(&sets, linter);
        let needs_ruby = fallback::has_ruby_code(&config, linter)
            || sets
                .iter()
                .any(|set| fallback::has_ruby_code(&set.config, linter));
        let targets: Vec<Target> = files
            .into_iter()
            .zip(sets)
            .map(|(path, cops)| Target { path, cops })
            .collect();
        profile.phase("choose cops");

        if options.stdin.is_some() {
            let mut source = Vec::new();
            io.input.read_to_end(&mut source)?;
            self.stdin = Some(source);
        }
        let request = Request {
            stdin: self.stdin.clone(),
            ignore_directives: options.ignore_disable_comments,
            check_directives: options.selection.only.is_none(),
            except: options.selection.except.clone(),
        };
        let mut summary = None;
        let passes = if !options.no_fallback && (needs_ruby || !lacking.is_empty()) {
            let settings = Settings {
                env,
                config: &config,
                command,
                purpose: notices::purpose(&lacking),
                options: options.for_rubocop(),
                paths,
                cache: options.cache,
                cache_root: options.cache_root.as_deref(),
                request: &request,
            };
            let fallback = Fallback::new(settings, &targets, linter);
            let lint = |listener: Listener<'_>| {
                summary = Some(fallback.lint(&targets, &mut project, listener)?);
                Ok(())
            };
            self.inspect(env, &config, io, &mut said, &BTreeSet::new(), lint)?
        } else {
            let lint = |listener: Listener<'_>| {
                (listener.started)(targets.len(), &Corrections::new())?;
                let mut each = |index: usize, mut report: FileReport| {
                    let target: &Target = &targets[index];
                    let may_lack_cops = target.cops.config.may_have_unknown_cops();
                    report.judge_directives(&|cop| linter.has(cop), may_lack_cops);
                    (listener.each)(target, report)
                };
                let result = linter.lint(&targets, &request, &mut each);
                result.map_err(|message| Stop::Message(format!("Error: {message}")))
            };
            self.inspect(env, &config, io, &mut said, &lacking, lint)?
        };
        profile.phase("lint and report");
        match &summary {
            Some(summary) => notices::fallback(summary, &said, options.profile, io.err)?,
            None => {
                notices::not_run(&lacking, io.err)?;
                if needs_ruby {
                    notices::not_loaded(&config, io.err)?;
                }
            }
        }
        notices::suggest_extensions(options, &config, env, io)?;
        if options.profile {
            profile.print(targets.len(), io.err)?;
        }
        Ok(if passes { SUCCESS } else { OFFENSES })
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
        env: &Env,
        config: &Config,
        io: &mut Io<'_>,
        said: &mut Vec<String>,
        not_run: &BTreeSet<String>,
        lint: impl FnOnce(Listener<'_>) -> Result<(), Stop>,
    ) -> Result<bool, Stop> {
        let options = &self.options;
        let outputs = self.outputs(env, config, io)?;
        let mut reporter = Reporter::new(options, config);
        let mut passes = true;
        let mut by_cop: BTreeMap<String, usize> = BTreeMap::new();
        let mut inspected = 0;
        let (mut errors, mut warnings) = (Vec::new(), Vec::new());
        let mut unsupported = Vec::new();
        let mut has_started = false;
        let mut written: io::Result<()> = Ok(());
        let printer = RefCell::new((outputs, self.stream(io)));
        let print = |step: &dyn Fn(&mut Formatter<'_>) -> std::fmt::Result| {
            let (outputs, stream) = &mut *printer.borrow_mut();
            let mut outputs = outputs.iter_mut();
            outputs.try_for_each(|output| output.write(*stream, step))
        };
        let result = lint(Listener {
            started: &mut |files, corrections| {
                has_started = true;
                print(&|f| f.started(files, corrections))
            },
            each: &mut |target, mut report| {
                inspected += 1;
                warnings.append(&mut report.warnings);
                if let Some(reason) = report.unsupported.take() {
                    unsupported.push(format!("{}: {reason}", env.smart(&target.path)));
                }
                let (file, file_passes) = reporter.file(&target.path, &target.cops, report);
                passes &= file_passes;
                for offense in file.offenses.iter().filter(|o| o.suppressed.is_none()) {
                    *by_cop.entry(offense.cop.to_string()).or_default() += 1;
                }
                written = print(&|f| f.file(&file));
                errors.extend(file.errors);
                match written.is_err() || (options.fail_fast && !file_passes) {
                    true => ControlFlow::Break(()),
                    false => ControlFlow::Continue(()),
                }
            },
        });
        written?;
        if has_started {
            let totals = Totals {
                inspected: inspected - unsupported.len(),
                not_run: not_run.iter().cloned().collect(),
            };
            print(&|f| f.finished(&totals))?;
        }
        drop(printer);
        result?;
        io.out.flush()?;
        for warning in warnings {
            writeln!(io.err, "{warning}")?;
            said.push(warning);
        }
        notices::errors(&errors, self.style, io.err)?;
        notices::unsupported(&unsupported, self.style, io.err)?;
        let is_quiet = ["q", "quiet"].contains(&options.last_format().unwrap_or_default());
        if io.err_is_terminal && env.var("CI").is_none() && !is_quiet {
            notices::how_to_learn_more(&by_cop, io.err)?;
        }
        Ok(passes && errors.is_empty() && unsupported.is_empty())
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
            let name = name.map_or("progress".into(), Value::to_string);
            formatters.push((name, options.output_path.clone()));
        }
        let stream_is_watched = match options.stderr {
            true => io.err_is_terminal,
            false => io.out_is_terminal,
        };
        let mut outputs = Vec::new();
        for (name, path) in formatters {
            let format = Format::from_name(&name).map_err(Stop::Message)?;
            let is_watched = path.is_none() && stream_is_watched;
            let context = Context {
                env,
                config,
                fail_level: report::fail_level(options, config),
                style: self.style.for_output(options.color, is_watched),
                links: options.display_style_guide,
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
        "the project has RuboCop {version}, and rustycop matches {} only",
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
