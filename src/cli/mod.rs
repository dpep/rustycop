//! The command line: options, which files and cops, formatters and exit codes.

mod args;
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
    find_files, relative, similar,
};
use crate::cop::Plugin;
use args::{Options, UsageError};
use format::{Context, Format, Formatter, Totals};
use lint::{Linter, Native, Request, Target};
use report::Reporter;
use std::collections::{BTreeSet, HashMap};
use std::io::{self, BufWriter, IsTerminal, Read, Write};
use std::ops::ControlFlow;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Instant;
use style::Style;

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
            eprintln!("rustycop: no working directory: {error}");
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
}

impl From<LoadError> for Stop {
    fn from(error: LoadError) -> Self {
        Stop::Message(error.to_string())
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
        Run { options, style }.start(args, &env, io, linter)
    });
    let (code, message) = match result {
        Ok(code) => (code, String::new()),
        Err(Stop::Message(message)) => (ERROR, format!("{}\n", style.red(&message))),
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
        let text = std::fs::read_to_string(&file)
            .map_err(|error| Stop::Message(format!("Error: {file}: {error}")))?;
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

    fn print(&self, files: usize, not_run: usize, err: &mut dyn Write) -> io::Result<()> {
        let total = self.started.elapsed().as_secs_f64() * 1e3;
        for (name, ms) in self.phases.iter().chain([&("total", total)]) {
            writeln!(err, "{name:<16} {ms:>9.1} ms")?;
        }
        writeln!(err, "{files} files, {not_run} cops not run")
    }
}

struct Run {
    options: Options,
    style: Style,
}

impl Run {
    fn start(
        mut self,
        args: &[String],
        env: &Env,
        io: &mut Io<'_>,
        linter: &dyn Linter,
    ) -> Result<u8, Stop> {
        let mut profile = Profile::start();
        let options = &self.options;
        if options.help {
            io.out.write_all(args::help().as_bytes())?;
            return Ok(SUCCESS);
        }
        if let Some(flag) = &options.needs_rubocop {
            return rubocop::run_instead(flag, args, env, io.err);
        }
        if options.version {
            notices::version(io.out)?;
            return Ok(SUCCESS);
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
        warn_all(&mut store, io.err)?;
        let config = store.for_cwd()?;
        if options.verbose_version {
            notices::verbose_version(&config, io.out)?;
            return Ok(SUCCESS);
        }
        if let Some(names) = &options.show_cops {
            show_cops::show_cops(&config, &env.cwd, names, io.out)?;
            return Ok(SUCCESS);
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
        warn_all(&mut store, io.err)?;
        profile.phase("find files");
        if options.list_target_files {
            for file in &files {
                writeln!(io.out, "{}", relative(file, &env.cwd))?;
            }
            return Ok(SUCCESS);
        }

        if !files.is_empty() {
            self.qualify_cops(&config, io.err)?;
        }
        let sets = self.cop_sets(&files, &mut store)?;
        warn_all(&mut store, io.err)?;
        let not_run = not_run(&sets, linter);
        let targets: Vec<Target> = files
            .into_iter()
            .zip(sets)
            .map(|(path, cops)| Target { path, cops })
            .collect();
        profile.phase("choose cops");

        let passes = self.inspect(&targets, &not_run, env, &config, io, linter)?;
        profile.phase("lint and report");
        notices::not_run(&not_run, io.err)?;
        notices::suggest_extensions(&self.options, &config, env, io)?;
        if self.options.profile {
            profile.print(targets.len(), not_run.len(), io.err)?;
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
                return Err(Stop::Message(with_hint(message, &registry.similar(name))));
            }
        }
        Ok(())
    }

    /// Each file's cops. Files under one config share a set.
    fn cop_sets(
        &self,
        files: &[String],
        store: &mut ConfigStore,
    ) -> Result<Vec<Arc<CopSet>>, Stop> {
        let mut by_config: HashMap<*const Config, Arc<CopSet>> = HashMap::new();
        let mut sets = Vec::with_capacity(files.len());
        for file in files {
            let config = store.for_file(file)?;
            let set = match by_config.get(&Arc::as_ptr(&config)) {
                Some(set) => set.clone(),
                None => {
                    config.check_parser_engine()?;
                    let set = Arc::new(CopSet::new(config.clone(), &self.options.selection)?);
                    by_config.insert(Arc::as_ptr(&config), set.clone());
                    set
                }
            };
            sets.push(set);
        }
        Ok(sets)
    }

    /// Lints and prints. `Ok(false)` if the run fails.
    fn inspect(
        &self,
        targets: &[Target],
        not_run: &BTreeSet<String>,
        env: &Env,
        config: &Config,
        io: &mut Io<'_>,
        linter: &dyn Linter,
    ) -> Result<bool, Stop> {
        let options = &self.options;
        let mut outputs = self.outputs(env, config, io)?;
        let mut stdin = None;
        if options.stdin.is_some() {
            let mut source = Vec::new();
            io.input.read_to_end(&mut source)?;
            stdin = Some(source);
        }
        let request = Request {
            stdin,
            ignore_directives: options.ignore_disable_comments,
            check_directives: options.selection.only.is_none(),
            except: options.selection.except.clone(),
        };

        for output in &mut outputs {
            output.write(self.stream(io), |f| f.started(targets.len()))?;
        }
        let mut reporter = Reporter::new(options, config);
        let mut passes = true;
        let mut inspected = 0;
        let (mut errors, mut warnings) = (Vec::new(), Vec::new());
        let mut unsupported = Vec::new();
        let mut written: io::Result<()> = Ok(());
        let stream = self.stream(io);
        let result = linter.lint(targets, &request, &mut |index, mut report| {
            let target = &targets[index];
            inspected += 1;
            warnings.append(&mut report.warnings);
            if let Some(reason) = report.unsupported.take() {
                unsupported.push(format!("{}: {reason}", env.smart(&target.path)));
            }
            let (file, file_passes) = reporter.file(&target.path, &target.cops, report);
            passes &= file_passes;
            for output in &mut outputs {
                written = output.write(stream, |f| f.file(&file));
                if written.is_err() {
                    return ControlFlow::Break(());
                }
            }
            errors.extend(file.errors);
            match options.fail_fast && !file_passes {
                true => ControlFlow::Break(()),
                false => ControlFlow::Continue(()),
            }
        });
        written?;
        let totals = Totals {
            inspected: inspected - unsupported.len(),
            not_run: not_run.iter().cloned().collect(),
        };
        for output in &mut outputs {
            output.write(self.stream(io), |f| f.finished(&totals))?;
        }
        result.map_err(|message| Stop::Message(format!("Error: {message}")))?;
        io.out.flush()?;
        for warning in warnings {
            writeln!(io.err, "{warning}")?;
        }
        notices::errors(&errors, self.style, io.err)?;
        notices::unsupported(&unsupported, self.style, io.err)?;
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
        .map_err(|error| Stop::Message(format!("Error: {path}: {error}")))
}

fn warn_all(store: &mut ConfigStore, err: &mut dyn Write) -> io::Result<()> {
    for warning in store.take_warnings() {
        writeln!(err, "{warning}")?;
    }
    Ok(())
}

/// Cops that are on for some config and that `linter` lacks. This is where a
/// fallback would take over.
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
