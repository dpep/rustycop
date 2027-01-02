//! The RuboCop process: `shim.rb`, run by the project's RuboCop.

use super::command::{Command, how_to_install};
use super::wire::Block;
use super::workers::Workers;
use crate::config::{Env, POINTER, wrong_ruby_for_rubocop};
use std::io::{Read, Write};
use std::os::unix::fs::DirBuilderExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{ChildStdin, ExitStatus, Stdio};
use std::time::{Duration, Instant};

pub(super) const SHIM: &str = include_str!("shim.rb");
/// Loaded by it.
pub(super) const ALLOWED: &str = include_str!("allowed.rb");

/// How long it may go without finishing a file, and what changes that.
const PATIENCE: Duration = Duration::from_secs(300);
const TIMEOUT: &str = "RUSTYCOP_RUBOCOP_TIMEOUT";

const POLL: Duration = Duration::from_millis(2);

/// How many lines an error quotes from each end of the output.
const QUOTED: usize = 6;

pub(super) struct Child {
    process: std::process::Child,
    /// Ruby ends when this closes, which the system sees to if we get killed.
    _lease: Option<ChildStdin>,
    shown: String,
    dir: PathBuf,
    results: Option<std::fs::File>,
    workers: Option<Workers>,
    /// Read from `results` and not handed out yet.
    unread: Vec<u8>,
    rounds: usize,
    patience: Duration,
    last_sign: Instant,
    /// When it has to be done.
    until: Option<Instant>,
    env: Env,
}

impl Child {
    /// # Errors
    /// When there is no such command, in words.
    pub(super) fn start(
        command: &Command,
        env: &Env,
        version: &str,
        job: &str,
        known: Option<&str>,
        stdin: Option<&[u8]>,
    ) -> Result<Self, String> {
        let dir = work_dir(env).map_err(|e| format!("cannot make a temporary directory: {e}"))?;
        let started = Self::start_in(&dir, command, env, version, job, known, stdin);
        if started.is_err() {
            let _ = std::fs::remove_dir_all(&dir);
        }
        started
    }

    fn start_in(
        dir: &Path,
        command: &Command,
        env: &Env,
        version: &str,
        job: &str,
        known: Option<&str>,
        stdin: Option<&[u8]>,
    ) -> Result<Self, String> {
        let workers = Workers::now(env);
        let prepare = || {
            std::fs::write(dir.join("shim.rb"), SHIM)?;
            std::fs::write(dir.join("allowed.rb"), ALLOWED)?;
            std::fs::write(dir.join("version"), version)?;
            let count = workers.iter().map(|it| format!("workers\t{}\n", it.count));
            let job: String = count.chain([job.to_owned()]).collect();
            std::fs::write(dir.join("job"), job)?;
            if let Some(known) = known {
                std::fs::write(dir.join("known"), known)?;
            }
            if let Some(source) = stdin {
                std::fs::write(dir.join("stdin"), source)?;
            }
            let output = std::fs::File::create(dir.join("output"))?;
            Ok((output.try_clone()?, output))
        };
        let (out, err) =
            prepare().map_err(|e: std::io::Error| format!("{}: {e}", dir.display()))?;
        let shown = command.shown();
        let mut process = command.process(env);
        process
            // First, so that a version that lacks the other options can say so.
            .arg("--require")
            .arg(dir.join("shim.rb"))
            // A server would run its own code, not ours. With a cache root of
            // its own RuboCop neither finds one nor stops it.
            .args(["--no-server", "--cache-root"])
            .arg(dir)
            .env("RUBOCOP_CACHE_ROOT", dir)
            .env_remove("RUBOCOP_OPTS")
            .stdin(Stdio::piped())
            .stdout(out)
            .stderr(err)
            .process_group(0);
        let mut process = process.spawn().map_err(|error| match error.kind() {
            std::io::ErrorKind::NotFound => {
                let why = wrong_ruby_for_rubocop(env);
                let why = why.map_or(String::new(), |why| format!("{POINTER}{why}"));
                format!("`{shown}` was not found{why}")
            }
            _ => format!("`{shown}` cannot be run: {error}"),
        })?;
        let mut lease = process.stdin.take();
        if let Some(lease) = &mut lease {
            // If it is gone already, that shows soon enough.
            let _ = lease.write_all(b"rustycop\n");
        }
        Ok(Self {
            process,
            workers,
            _lease: lease,
            shown,
            dir: dir.into(),
            results: None,
            unread: Vec::new(),
            rounds: 0,
            patience: patience(env),
            last_sign: Instant::now(),
            until: None,
            env: env.clone(),
        })
    }

    /// Has it stopped if it is still at work then.
    pub(super) fn stop_at(&mut self, until: Option<Instant>) {
        self.until = until;
    }

    /// Waits for its first word.
    pub(super) fn hello(&mut self) -> Result<String, String> {
        let path = self.dir.join("hello");
        loop {
            let status = self.exit_status()?;
            if path.exists() {
                self.last_sign = Instant::now();
                return std::fs::read_to_string(&path).map_err(|_| self.garbled());
            }
            if let Some(status) = status {
                return Err(self.ended(status, "before it got to inspect files"));
            }
            self.wait()?;
        }
    }

    /// In how many processes it inspects so many files. `None` if only it knows.
    pub(super) fn workers(&self, files: usize) -> Option<Workers> {
        Some(self.workers.as_ref()?.for_files(files))
    }

    /// Starts a round of work. An empty one lets it go.
    pub(super) fn ask(&mut self, work: &str) -> Result<(), String> {
        self.rounds += 1;
        self.last_sign = Instant::now();
        let part = self.dir.join("part");
        std::fs::write(&part, work)
            .and_then(|()| std::fs::rename(&part, self.dir.join(format!("work{}", self.rounds))))
            .map_err(|error| format!("{}: {error}", self.dir.display()))
    }

    /// The next file's results, or `None` at the end of the round.
    pub(super) fn next(&mut self) -> Result<Option<Block>, String> {
        const END: &[u8] = b"\nend\n";
        const DONE: &[u8] = b"done\n";
        loop {
            if self.unread.starts_with(DONE) {
                self.unread.drain(..DONE.len());
                return Ok(None);
            }
            if let Some(at) = memchr::memmem::find(&self.unread, END) {
                let block: Vec<u8> = self.unread.drain(..at + END.len()).collect();
                let text = std::str::from_utf8(&block).ok();
                let block = text.and_then(|text| Block::read(&mut text.lines()));
                return block.map(Some).ok_or_else(|| self.garbled());
            }
            // Asked before reading, so that nothing it wrote last is missed.
            let status = self.exit_status()?;
            if self.read()? {
                continue;
            }
            if let Some(status) = status {
                return Err(self.ended(status, "before it was done"));
            }
            self.wait()?;
        }
    }

    /// What it printed, once it has ended.
    pub(super) fn finish(mut self) -> String {
        if self.ask("").is_ok() {
            while matches!(self.exit_status(), Ok(None)) && self.wait().is_ok() {}
        }
        self.output()
    }

    fn read(&mut self) -> Result<bool, String> {
        if self.results.is_none() {
            self.results = std::fs::File::open(self.dir.join("results")).ok();
        }
        let Some(results) = &mut self.results else {
            return Ok(false);
        };
        let before = self.unread.len();
        results
            .read_to_end(&mut self.unread)
            .map_err(|error| format!("cannot read RuboCop's results: {error}"))?;
        let grew = self.unread.len() > before;
        if grew {
            self.last_sign = Instant::now();
        }
        Ok(grew)
    }

    fn exit_status(&mut self) -> Result<Option<ExitStatus>, String> {
        let status = self.process.try_wait();
        status.map_err(|error| format!("lost `{}`: {error}", self.shown))
    }

    fn wait(&mut self) -> Result<(), String> {
        if self.last_sign.elapsed() > self.patience {
            return Err(format!(
                "`{}` made no progress for {} seconds, so RustyCop stopped it. ${TIMEOUT} sets how \
                 long to wait, as in {TIMEOUT}=600.{}",
                self.shown,
                self.patience.as_secs(),
                self.quote()
            ));
        }
        if self.until.is_some_and(|until| Instant::now() >= until) {
            return Err(format!("`{}` took too long", self.shown));
        }
        std::thread::sleep(POLL);
        Ok(())
    }

    fn ended(&self, status: ExitStatus, when: &str) -> String {
        // The shell's and rbenv's code for a command that isn't there.
        let is_missing = status.code() == Some(127);
        if (is_missing || self.shown.starts_with("bundle "))
            && let Some(why) = wrong_ruby_for_rubocop(&self.env)
        {
            // Bundler's backtrace would only hide it.
            let output = self.output();
            let said = output.lines().find(|line| !line.trim().is_empty());
            let said = said.map_or(String::new(), |line| format!("{POINTER}It printed: {line}"));
            return format!(
                "`{}` stopped {when} ({status}).{POINTER}{why}{said}",
                self.shown
            );
        }
        let hint = match is_missing {
            true => format!("\n{}", how_to_install()),
            false => format!(
                "\nRun `{}` to see all of it. To go without RuboCop's cops, pass --no-fallback.",
                self.shown
            ),
        };
        format!(
            "`{}` stopped {when} ({status}).{}{hint}",
            self.shown,
            self.quote()
        )
    }

    pub(super) fn garbled(&self) -> String {
        format!(
            "`{}` gave results that RustyCop can't read. Code that config loads may print to \
             stdout; `{} -f json` shows it.{}",
            self.shown,
            self.shown,
            self.quote()
        )
    }

    fn output(&self) -> String {
        let bytes = std::fs::read(self.dir.join("output")).unwrap_or_default();
        String::from_utf8_lossy(&bytes).into_owned()
    }

    fn quote(&self) -> String {
        let output = self.output();
        let lines: Vec<&str> = output.lines().filter(|l| !l.trim().is_empty()).collect();
        // Ruby puts the error first, and programs around it put it last.
        let quoted = match lines.len() {
            0 => return " It printed nothing.".into(),
            count if count <= 2 * QUOTED => lines.join("\n  "),
            count => {
                let (first, last) = (&lines[..QUOTED], &lines[count - QUOTED..]);
                format!("{}\n  ...\n  {}", first.join("\n  "), last.join("\n  "))
            }
        };
        format!(" It printed:\n  {quoted}")
    }
}

impl Drop for Child {
    fn drop(&mut self) {
        if let Ok(None) = self.process.try_wait() {
            let group = self.process.id() as libc::pid_t;
            // SAFETY: a system call that takes no pointers. The process leads
            // a group of its own, and as we haven't waited for it, its id
            // can't have gone to another.
            unsafe { libc::killpg(group, libc::SIGKILL) };
            let _ = self.process.wait();
        }
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

pub(crate) fn patience(env: &Env) -> Duration {
    let seconds = env.var(TIMEOUT).and_then(|text| text.parse().ok());
    seconds.map_or(PATIENCE, Duration::from_secs)
}

/// Only we can look into it, as Ruby runs code from there.
pub(crate) fn work_dir(env: &Env) -> std::io::Result<PathBuf> {
    let parent = env.var("TMPDIR").filter(|dir| !dir.is_empty());
    let now = std::time::UNIX_EPOCH.elapsed().unwrap_or_default();
    let name = format!("rustycop-{}-{}", std::process::id(), now.as_nanos());
    let dir = Path::new(parent.unwrap_or("/tmp")).join(name);
    std::fs::DirBuilder::new().mode(0o700).create(&dir)?;
    std::fs::canonicalize(dir)
}
