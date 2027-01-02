//! Runs the cops we lack in the project's RuboCop, whoever wrote them, and
//! makes one report of its results and ours. DESIGN.md D6 has the reasons.
//!
//! A file's part for RuboCop is usually the cops we lack. It is the whole file
//! where the two would not add up: we can't read it, or we and RuboCop don't
//! see the same cops there.

mod cache;
mod child;
mod command;
mod correct;
mod facts;
mod interpret;
mod known;
mod record;
mod route;
#[cfg(test)]
mod tests;
mod triggers;
mod wire;
mod workers;

pub(crate) use cache::default_cache_root;
pub(crate) use command::{Command, TakenOver, how_to_install};
pub(crate) use facts::Corrections;
pub(crate) use interpret::{Verdict, Verdicts};
pub(crate) use known::Known;

use crate::cli::RUBOCOP_VERSION;
use crate::cli::lint::{FileReport, Linter, Offense, Request, SYNTAX, Target};
use crate::config::{
    Config, ConfigFiles, CopSet, Env, LoadError, Map, Registry, Value, department_of,
    lockfile_path, yaml,
};
use crate::directive::REDUNDANT_DISABLE;
use crate::engine::{PANICKED, in_parallel};
use crate::source::Source;
use crate::versions::{Release, Version};
use cache::{Cache, Digest};
use child::{ALLOWED, Child, SHIM};
pub(crate) use child::{patience, work_dir};
use facts::Facts;
use interpret::{Check, Findings, Interpreter};
use memchr::memmem;
use record::{Part, Record};
use route::Shared;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io;
use std::ops::ControlFlow;
use std::sync::{Arc, mpsc};
use std::time::Instant;
use triggers::{Candidate, Triggers};
use wire::Block;
use workers::Workers;

/// Up to this many files it isn't worth keeping their results together.
const ALONE: usize = 100;

/// What the command line knows of the project.
pub(crate) trait Project {
    fn cops_for(&mut self, file: &str) -> Result<Arc<CopSet>, LoadError>;

    /// Every file where targets are looked for, whether it is one or not.
    fn listing(&mut self) -> Vec<String>;
}

pub(crate) struct Settings<'a> {
    pub(crate) env: &'a Env,
    /// The working directory's.
    pub(crate) config: &'a Config,
    pub(crate) command: Command,
    /// What the run needs RuboCop for, for when there is none.
    pub(crate) purpose: String,
    /// `Options::for_rubocop`
    pub(crate) options: Vec<Vec<String>>,
    /// The options of the command line, by RuboCop's keys.
    pub(crate) given: Vec<String>,
    /// Whether `--parallel` is on, and can be.
    pub(crate) parallel: bool,
    pub(crate) paths: &'a [String],
    /// The only files to lint, if not all that are found.
    pub(crate) changed: Option<&'a HashSet<String>>,
    pub(crate) cache: Option<bool>,
    pub(crate) cache_root: Option<&'a str>,
    pub(crate) request: &'a Request,
    /// For config that isn't on disk as it counts.
    pub(crate) states: Option<ConfigStates>,
    /// When RuboCop has to be done.
    pub(crate) until: Option<Instant>,
    /// The project's RuboCop, if it isn't the reference.
    pub(crate) version: Option<&'static Version>,
    /// For what RuboCop prints while it loads.
    pub(crate) colors: bool,
}

/// Config files as RuboCop has to see them, by when it loads a config.
pub(crate) struct ConfigStates {
    pub(crate) first: ConfigFiles,
    /// For all but `loaded_first`.
    pub(crate) late: ConfigFiles,
    pub(crate) loaded_first: Vec<String>,
}

/// Why there is no result, or only a part of one.
pub(crate) enum Failed {
    Config(LoadError),
    Output(io::Error),
    /// RuboCop has this version, so what we do ourselves may not match.
    OtherVersion(String),
    /// RuboCop has another view of this part of the config than we have.
    Misread(String),
    /// RuboCop could not be run, or not to the end.
    RuboCop(String),
    /// Our own linter gave up.
    Native(String),
}

impl From<io::Error> for Failed {
    fn from(error: io::Error) -> Self {
        Self::Output(error)
    }
}

impl From<LoadError> for Failed {
    fn from(error: LoadError) -> Self {
        Self::Config(error)
    }
}

/// The cops that RuboCop has to be asked about, and why, with the number of files.
pub(crate) type Asked = BTreeMap<String, BTreeMap<String, usize>>;

fn cached(items: &[Item]) -> usize {
    let is_known = |item: &&Item| matches!(item.work, Work::Known(_));
    items.iter().filter(is_known).count()
}

fn asked(items: &[Item]) -> Option<Asked> {
    let mut asked = Asked::new();
    let mut add = |cop: &String, reason: &str| {
        let reasons = asked.entry(cop.clone()).or_default();
        *reasons.entry(reason.into()).or_default() += 1;
    };
    for item in items {
        let Work::Ask(ask) = &item.work else { continue };
        match (&ask.partly, &ask.part) {
            (Some(partly), _) => {
                for (cop, reason) in &partly.left {
                    add(cop, reason);
                }
            }
            (None, Part::Some(cops)) => {
                for cop in cops {
                    add(cop, "what it reads besides the file has changed");
                }
            }
            (None, _) => {
                for cop in item.cops.as_ref()? {
                    add(cop, "");
                }
            }
        }
    }
    Some(asked)
}

/// Starts the reason for a file whose config we read in another way than the project's RuboCop.
const DISAGREE: &str = "the two disagree on their config";

/// What RuboCop did.
#[derive(Debug, Default)]
pub(crate) struct Summary {
    /// Files in the run.
    pub(crate) targets: usize,
    /// Files that RuboCop inspected now, rather than in an earlier run.
    pub(crate) inspected: usize,
    /// Files whose results were in the cache.
    pub(crate) cached: usize,
    /// Those of them that it also corrects, each alone.
    pub(crate) correcting: usize,
    /// Whether it was started.
    pub(crate) has_started: bool,
    /// The processes that inspected files, in the round with the most of them.
    pub(crate) workers: Option<Workers>,
    /// Cops that are RuboCop's to run, with the reason.
    pub(crate) cops: BTreeMap<String, String>,
    /// Those that RuboCop had to be asked about. `None` if some files were RuboCop's alone.
    pub(crate) asked: Option<Asked>,
    /// Why some files were RuboCop's alone, with their number.
    pub(crate) whole: BTreeMap<String, usize>,
    /// The files among them that we panicked on, with the panic.
    pub(crate) panicked: BTreeMap<String, String>,
    /// What it printed.
    pub(crate) output: String,
}

impl Summary {
    /// Why no cop of ours ran, if that is a bug of ours: on each file that was not RuboCop's for
    /// another reason, the two disagree on the config.
    pub(crate) fn disagreement(&self) -> Option<&str> {
        let is_all = self.whole.values().sum::<usize>() == self.targets;
        let mut reasons = self.whole.keys().filter(|why| why.starts_with(DISAGREE));
        reasons.next().filter(|_| is_all).map(String::as_str)
    }

    /// Takes note if `reason`, for which a file is RuboCop's alone, is a panic.
    fn note_panic(&mut self, item: &Item, reason: Option<&String>) {
        if let Some(panic) = reason.filter(|reason| reason.starts_with(PANICKED)) {
            self.panicked
                .insert(item.target.path.clone(), panic.clone());
        }
    }
}

/// Hears of a run.
pub(crate) struct Listener<'a> {
    /// Gets the number of files, before the first report.
    pub(crate) started: &'a mut dyn FnMut(usize, &Corrections) -> io::Result<()>,
    /// Gets each file's report, in order, and may end the run.
    pub(crate) each: &'a mut dyn FnMut(&Target, FileReport) -> ControlFlow<()>,
}

/// RuboCop's answers that came before they were waited for, in a round that asks.
type Answers = Option<HashMap<String, Block>>;

/// Files under one config.
struct Group {
    cops: Arc<CopSet>,
    /// One of them.
    example: String,
    digest: String,
}

#[derive(Clone, Debug)]
struct Item {
    target: Target,
    /// Its place among the files that our linter gets.
    native: Option<usize>,
    /// Among `groups`, unless only RuboCop knew of the file.
    group: Option<usize>,
    /// Why RuboCop inspects all of the file, if that is known from the start.
    whole: Option<String>,
    /// Whether RuboCop has cops to run on it.
    is_shared: bool,
    /// The cops that are RuboCop's there, if that is clear and matters.
    cops: Option<Vec<String>>,
    text: Text,
    work: Work,
}

/// Which text of a file it is, in a run that corrects.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Text {
    /// As it is on disk.
    #[default]
    Original,
    /// After some corrections.
    Corrected {
        number: usize,
        /// Otherwise only corrections matter there.
        is_last: bool,
    },
}

impl Text {
    fn is_passing(self) -> bool {
        matches!(self, Text::Corrected { is_last: false, .. })
    }
}

impl Item {
    /// What RuboCop's answer is told by. No target has two slashes in a row.
    fn id(&self) -> Cow<'_, str> {
        match self.text {
            Text::Original => Cow::Borrowed(&self.target.path),
            Text::Corrected { number, .. } => format!("{}//{number}", self.target.path).into(),
        }
    }
}

/// What is left to do for RuboCop's part.
#[derive(Clone, Debug)]
enum Work {
    Nothing,
    Known(Box<Block>),
    Ask(Box<Ask>),
}

#[derive(Clone, Debug)]
struct Ask {
    part: Part,
    key: String,
    /// Digest of the file, as it was looked up.
    content: String,
    /// What the cache has of it.
    record: Record,
    /// What we have done of it ourselves.
    partly: Option<Partly>,
}

/// RuboCop's share of a file after some of its cops were left out.
#[derive(Clone, Debug)]
struct Partly {
    /// The cops for RuboCop to run: all that are left for some file.
    team: Arc<[String]>,
    /// Those of them that this file needs it for, and why.
    left: Vec<(String, String)>,
    /// For the file's other cops.
    block: Block,
    /// What ran here, with the results.
    checked: Vec<String>,
    findings: Option<Arc<Findings>>,
}

/// A file while its share is being made smaller.
#[derive(Default)]
struct Job {
    /// Among the items.
    place: usize,
    /// Cops that RuboCop wouldn't call.
    idle: Vec<String>,
    /// Cops with something to do, except those that found nothing here.
    left: Vec<String>,
    /// The ones that may run here.
    may: Vec<String>,
    findings: Option<Findings>,
}

/// Our linter's reports, which come in on their own time.
struct Reports {
    receive: mpsc::Receiver<(usize, FileReport)>,
    early: HashMap<usize, FileReport>,
}

impl Reports {
    fn take(&mut self, index: usize) -> Result<FileReport, Failed> {
        self.peek(index)?;
        Ok(self.early.remove(&index).expect("just seen"))
    }

    fn peek(&mut self, index: usize) -> Result<&FileReport, Failed> {
        while !self.early.contains_key(&index) {
            match self.receive.recv() {
                Ok((index, report)) => self.early.insert(index, report),
                // `lint` has the message.
                Err(_) => return Err(Failed::Native(String::new())),
            };
        }
        Ok(&self.early[&index])
    }
}

/// One run.
pub(crate) struct Fallback<'a> {
    settings: Settings<'a>,
    linter: &'a dyn Linter,
    cache: Cache,
    groups: Vec<Group>,
    /// By target: what our linter gets, so that nobody reads it again to look it up.
    /// `None` for one that isn't plain text. Empty where files are corrected.
    sources: Vec<Option<Arc<str>>>,
    job: String,
    /// What all records depend on.
    context: String,
    /// `--only` names nothing but our linter's cops.
    only_ours: bool,
    /// By group. `None` where no full run has compared the two sides yet.
    verdicts: Vec<Option<Verdicts>>,
    child: Option<Child>,
    /// The same before it was heard, if it was started ahead of `greet`.
    starting: Option<Result<Child, String>>,
    /// From `meet`.
    facts: Option<Facts>,
    summary: Summary,
    is_serial: bool,
    /// Results don't wait for RuboCop, so they may lack something and aren't kept.
    without_ruby: bool,
}

impl<'a> Fallback<'a> {
    pub(crate) fn new(settings: Settings<'a>, targets: &[Target], linter: &'a dyn Linter) -> Self {
        let cache = Cache::new(
            settings.config,
            settings.env,
            settings.cache,
            settings.cache_root,
        );
        let mut groups: Vec<Group> = Vec::new();
        for target in targets {
            let is_known = groups.iter().any(|g| Arc::ptr_eq(&g.cops, &target.cops));
            if !is_known {
                groups.push(Group {
                    cops: target.cops.clone(),
                    example: target.path.clone(),
                    digest: config_digest(&target.cops.config),
                });
            }
        }
        let names = groups.iter().flat_map(|g| g.cops.config.registry().names());
        let core = Registry::core();
        let (core, others): (BTreeSet<&str>, BTreeSet<&str>) = names
            .filter(|cop| linter.has(cop))
            .partition(|cop| core.index(cop).is_some());
        let mut released: BTreeMap<[&str; 2], Vec<&str>> = BTreeMap::new();
        let mut ported = Vec::new();
        for cop in others {
            match linter.release_of(cop) {
                Some(Release { gem, version }) => {
                    released.entry([gem, version]).or_default().push(cop);
                }
                None => ported.push(cop),
            }
        }
        let mut only = settings.options.iter().filter(|o| o[1] == "only");
        let only_ours = only
            .next()
            .is_some_and(|only| only[2..].iter().all(|cop| linter.has(cop)));
        let mut options = String::new();
        wire::line(&mut options, ["native"].into_iter().chain(core));
        for (gem, cops) in released {
            let fields = ["released"].into_iter().chain(gem).chain(cops);
            wire::line(&mut options, fields);
        }
        // Their Ruby class comes from a gem or the project, as it should.
        wire::line(&mut options, ["ported"].into_iter().chain(ported));
        for option in &settings.options {
            wire::line(&mut options, option.iter().map(String::as_str));
        }
        if settings.version.is_some() {
            let colors = settings.colors.to_string();
            wire::line(&mut options, ["flag", "color", &colors]);
        }
        let mut job = options.clone();
        if let Some(states) = &settings.states {
            for (kind, files) in [("first", &states.first), ("late", &states.late)] {
                for (path, text) in &**files {
                    wire::line(&mut job, [kind, path, text]);
                }
            }
            let first = &states.loaded_first;
            let first = groups
                .iter()
                .filter(|g| first.iter().any(|path| *path == g.cops.config.path()));
            for group in first {
                wire::line(&mut job, ["loads_first", &group.example]);
            }
        }
        for group in &groups {
            wire::line(&mut job, ["config", &group.example]);
        }
        for path in settings.paths {
            wire::line(&mut job, ["path", path]);
        }
        if settings.request.stdin.is_some() {
            wire::line(&mut job, ["stdin"]);
        }
        let mut context = Digest::default();
        context
            .add(env!("CARGO_PKG_VERSION"))
            .add(version(&settings))
            .add(SHIM)
            .add(ALLOWED)
            .add(options);
        Self {
            linter,
            cache,
            groups,
            sources: Vec::new(),
            job,
            context: context.text(),
            only_ours,
            verdicts: Vec::new(),
            child: None,
            starting: None,
            facts: None,
            summary: Summary::default(),
            is_serial: false,
            without_ruby: false,
            settings,
        }
    }

    /// For another version: has RuboCop look at the project before anything is
    /// printed, and gives what it printed itself.
    pub(crate) fn meet(&mut self, project: &mut dyn Project) -> Result<String, Failed> {
        let key = self.facts_key();
        let facts = match self.known_facts(&key, project) {
            Some(facts) => facts,
            None => self.greet(&key, None, project)?,
        };
        if let Some(name) = facts.misread.first() {
            return Err(Failed::Misread(name.clone()));
        }
        Ok(self.facts.insert(facts).notice.clone())
    }

    /// Lints with both sides at once.
    pub(crate) fn lint(
        mut self,
        targets: &[Target],
        project: &mut dyn Project,
        listener: Listener<'_>,
    ) -> Result<Summary, Failed> {
        if let Some(mode) = self.settings.request.correcting {
            self.correct(targets, project, listener, mode)?;
            return Ok(self.finish());
        }
        if targets.len() > ALONE && self.cache.is_on() {
            self.cache.start_run(self.run_key());
        }
        let read = self.read(targets);
        self.sources = read.iter().map(|target| target.text.clone()).collect();
        self.beside_ours(&read, |this, reports| {
            this.merge(targets, project, listener, reports)
        })?;
        Ok(self.finish())
    }

    /// The targets with their text. Opening a file costs more than reading it.
    fn read(&self, targets: &[Target]) -> Vec<Target> {
        let mut read = Vec::with_capacity(targets.len());
        in_parallel(
            targets,
            threads(),
            |_, target| {
                let is_on_disk = target.text.is_none() && self.settings.request.stdin.is_none();
                let text = is_on_disk.then(|| std::fs::read_to_string(&target.path).ok());
                Target {
                    text: text.flatten().map(Arc::from).or(target.text.clone()),
                    ..target.clone()
                }
            },
            |index, target| {
                read.push(target.unwrap_or_else(|_| targets[index].clone()));
                ControlFlow::Continue(())
            },
        );
        read
    }

    /// Runs our linter on a thread of its own, and `merge` on its reports.
    fn beside_ours(
        &mut self,
        targets: &[Target],
        merge: impl FnOnce(&mut Self, Reports) -> Result<(), Failed>,
    ) -> Result<(), Failed> {
        let (linter, request) = (self.linter, self.settings.request);
        let (send, receive) = mpsc::channel();
        std::thread::scope(|scope| {
            let native = scope.spawn(move || {
                let mut each = |index, report| match send.send((index, report)) {
                    Ok(()) => ControlFlow::Continue(()),
                    // The run is over.
                    Err(_) => ControlFlow::Break(()),
                };
                linter.lint(targets, request, &mut each)
            });
            let reports = Reports {
                receive,
                early: HashMap::new(),
            };
            let merged = merge(self, reports);
            let native = match native.join() {
                Ok(native) => native,
                Err(panic) => std::panic::resume_unwind(panic),
            };
            match (merged, native) {
                (Err(Failed::Native(_)), Err(message)) => Err(Failed::Native(message)),
                (merged, _) => merged,
            }
        })
    }

    fn finish(mut self) -> Summary {
        if let Some(child) = self.child.take() {
            self.summary.output = child.finish();
        }
        self.cache.finish_run();
        self.cache.prune();
        self.summary
    }

    fn merge(
        &mut self,
        targets: &[Target],
        project: &mut dyn Project,
        listener: Listener<'_>,
        mut reports: Reports,
    ) -> Result<(), Failed> {
        let Listener { started, each } = listener;
        let facts_key = self.facts_key();
        let known = self.facts.take();
        let mut facts = match known.or_else(|| self.known_facts(&facts_key, project)) {
            Some(facts) => facts,
            None => self.greet(&facts_key, None, project)?,
        };
        self.point_at(&facts_key);
        let mut shared = self.share(&facts);
        let mut items = self.plan(targets, &facts, &shared, project)?;
        self.summary.cached = cached(&items);
        self.interpret(&mut items, &shared, &facts, true);
        let mut alone = self.find_alone(&mut items, &mut reports, &shared, &facts)?;
        let asks = |items: &[Item]| items.iter().any(|item| matches!(item.work, Work::Ask(_)));
        if self.child.is_none() && asks(&items) {
            let now = self.greet(&facts_key, Some(&facts), project)?;
            if now.text != facts.text {
                facts = now;
                shared = self.share(&facts);
                items = self.plan(targets, &facts, &shared, project)?;
                self.summary.cached = cached(&items);
                self.interpret(&mut items, &shared, &facts, true);
                alone = self.find_alone(&mut items, &mut reports, &shared, &facts)?;
            }
        }
        for shared in &shared {
            self.summary.cops.extend(shared.reasons());
        }
        self.summary.targets = items.len();
        self.summary.asked = asked(&items);
        started(items.len(), &facts.corrections)?;

        // In the items' order. Those after a file that turned out to be RuboCop's
        // alone have to wait.
        let mut waiting: Vec<Settled> = Vec::new();
        let mut again: Vec<usize> = Vec::new();
        let mut answers = self.ask(&items)?;
        let candidates = self.unchecked(&shared, &facts);
        let mut check = self.check(&candidates, &items, &facts);
        for (i, item) in items.iter().enumerate() {
            let block = match &item.work {
                Work::Nothing => None,
                Work::Known(block) => Some((**block).clone()),
                Work::Ask(ask) => Some(self.answer(&mut answers, item, ask, &facts)?),
            };
            if let (Some(check), Some(block)) = (&mut check, &block) {
                check.hear(i, block);
            }
            let report = item.native.map(|native| reports.take(native)).transpose()?;
            let settled = match report {
                Some(report) if alone.contains(&i) => {
                    let ours = OnlyHere::of(report, &self.only_here(&facts), item);
                    Settled::Done(ours.beside(block.unwrap_or_default()))
                }
                report => self.settle(item, block, &shared, &facts, report),
            };
            if matches!(settled, Settled::Again(_)) {
                again.push(i);
            }
            match settled {
                Settled::Done(report) if waiting.is_empty() => {
                    if each(&item.target, report).is_break() {
                        return Ok(());
                    }
                }
                settled => waiting.push(settled),
            }
        }
        self.round_is_over(&answers)?;
        if let Some(check) = check {
            let cops_of = |i: usize| match &items[i] {
                // RuboCop has to inspect all of these.
                _ if again.contains(&i) => (0, &[][..]),
                item => (
                    item.group.unwrap_or_default(),
                    item.cops.as_deref().unwrap_or_default(),
                ),
            };
            self.keep_verdicts(check.finish(&candidates, cops_of), &facts);
        }
        if again.is_empty() {
            return Ok(());
        }

        for i in &again {
            items[*i].work = self.look_up(&items[*i], Part::Whole, &facts);
        }
        let left = again.iter().map(|i| &items[*i]);
        if left.clone().any(|item| matches!(item.work, Work::Ask(_))) && self.child.is_none() {
            self.greet(&facts_key, Some(&facts), project)?;
        }
        let mut answers = self.ask(left)?;
        let first = items.len() - waiting.len();
        for (item, settled) in items[first..].iter().zip(waiting) {
            let report = match (settled, &item.work) {
                (Settled::Done(report), _) => report,
                (Settled::Again(ours), Work::Known(block)) => ours.beside((**block).clone()),
                (Settled::Again(ours), Work::Ask(ask)) => {
                    ours.beside(self.answer(&mut answers, item, ask, &facts)?)
                }
                (Settled::Again(_), Work::Nothing) => unreachable!("looked up above"),
            };
            if each(&item.target, report).is_break() {
                return Ok(());
            }
        }
        self.round_is_over(&answers)
    }

    /// For a serial run, the files that our reports show to be RuboCop's alone. Found out
    /// later, it would see them twice, and after all others.
    fn find_alone(
        &mut self,
        items: &mut [Item],
        reports: &mut Reports,
        shared: &[Shared],
        facts: &Facts,
    ) -> Result<HashSet<usize>, Failed> {
        let mut alone = HashSet::new();
        let asks = |item: &Item| matches!(item.work, Work::Ask(_));
        if !self.is_serial || !items.iter().any(asks) {
            return Ok(alone);
        }
        let only_here = self.only_here(facts);
        for (i, item) in items.iter_mut().enumerate() {
            let (Some(native), Some(group), None) = (item.native, item.group, &item.whole) else {
                continue;
            };
            let report = reports.peek(native)?;
            let is_sent = asks(item);
            let reason = why_again(report, None, &shared[group], facts, &only_here);
            let reason = reason.or_else(|| {
                let may_differ = is_sent && report.has_syntax_error();
                may_differ.then(|| "they have a syntax error".into())
            });
            if let Some(reason) = reason {
                *self.summary.whole.entry(reason).or_default() += 1;
                item.work = self.look_up(item, Part::Whole, facts);
                item.cops = None;
                alone.insert(i);
            }
        }
        Ok(alone)
    }

    /// What tells this run from those over other files. What a record depends on is
    /// in its own name.
    fn run_key(&self) -> String {
        let mut digest = Digest::default();
        digest.add("run").add(&self.context);
        digest.add(&self.settings.env.cwd);
        for path in self.settings.paths {
            digest.add(path);
        }
        digest.text()
    }

    /// What the answer to `job` depends on, except what `Facts::stamp` covers.
    fn facts_key(&self) -> String {
        let env = self.settings.env;
        let mut digest = Digest::default();
        digest.add(&self.context).add(&env.cwd);
        // RuboCop takes any file from stdin for Ruby.
        digest.add(self.settings.request.stdin.is_some().to_string());
        for word in &self.settings.command.words {
            digest.add(word);
        }
        let prefixes = ["BUNDLE_", "RUBY", "GEM_", "RBENV_", "RAILS_ENV"];
        for (name, value) in &env.vars {
            if name == "PATH" || prefixes.iter().any(|prefix| name.starts_with(prefix)) {
                digest.add(name).add(value);
            }
        }
        let lockfile = lockfile_path(env).unwrap_or_default();
        let gemfile = lockfile
            .strip_suffix(".lock")
            .unwrap_or_default()
            .to_string();
        let files = [lockfile, gemfile, env.expand(".ruby-version")];
        for path in files.iter().chain([&env.expand(".tool-versions")]) {
            digest.add(std::fs::read(path).unwrap_or_default());
        }
        for group in &self.groups {
            digest.add(&group.digest);
        }
        digest.text()
    }

    /// RuboCop's answer from an earlier run, if nothing behind it changed.
    fn known_facts(&self, key: &str, project: &mut dyn Project) -> Option<Facts> {
        let record = self.cache.get(key)?;
        let (stamp, text) = record.split_once('\n')?;
        let facts = Facts::read(text.into())?;
        (self.stamp(&facts, project)? == stamp).then_some(facts)
    }

    fn stamp(&self, facts: &Facts, project: &mut dyn Project) -> Option<String> {
        let paths = self.settings.paths;
        facts.stamp(&self.settings.env.cwd, || {
            let mut listing = project.listing();
            listing.extend_from_slice(paths);
            listing
        })
    }

    /// `known` is an earlier answer that should still hold: then a start is quicker.
    fn start(&self, known: Option<&Facts>) -> Result<Child, String> {
        let Settings {
            env,
            command,
            request,
            ..
        } = &self.settings;
        let (version, stdin) = (version(&self.settings), request.stdin.as_deref());
        let known = known.map(|facts| &*facts.text);
        match self.settings.version {
            None => Child::start(command, env, version, &self.job, known, stdin),
            Some(_) => {
                let mut job = self.job.clone();
                for group in &self.groups {
                    wire::line(&mut job, ["reading", &reading(&group.cops.config)]);
                }
                Child::start(command, env, version, &job, known, stdin)
            }
        }
    }

    /// Starts RuboCop, unless that is done, and hears what it makes of the project.
    fn greet(
        &mut self,
        key: &str,
        known: Option<&Facts>,
        project: &mut dyn Project,
    ) -> Result<Facts, Failed> {
        let version = version(&self.settings);
        let child = self.starting.take().unwrap_or_else(|| self.start(known));
        let mut child = child.map_err(|message| {
            let purpose = &self.settings.purpose;
            Failed::RuboCop(format!("{purpose}, and {message}.\n{}", how_to_install()))
        })?;
        child.stop_at(self.settings.until);
        let text = child.hello().map_err(Failed::RuboCop)?;
        let facts = Facts::read(text).ok_or_else(|| Failed::RuboCop(child.garbled()))?;
        if facts.version != version {
            return Err(Failed::OtherVersion(facts.version));
        }
        if facts.views.len() != self.groups.len() {
            return Err(Failed::RuboCop(child.garbled()));
        }
        if self.cache.is_on()
            && let Some(stamp) = self.stamp(&facts, project)
        {
            self.cache.put(key, &format!("{stamp}\n{}", facts.text));
        }
        self.child = Some(child);
        self.summary.has_started = true;
        Ok(facts)
    }

    fn share(&mut self, facts: &Facts) -> Vec<Shared> {
        self.is_serial = is_serial(&self.settings, facts);
        let keys = self.groups.iter().map(|group| verdicts_key(group, facts));
        // Cops are interpreted as the reference would call them.
        let is_reference = self.settings.version.is_none();
        let known = keys.map(|key| Verdicts::read(&self.cache.get(&key).filter(|_| is_reference)?));
        self.verdicts = known.collect();
        for (verdicts, view) in self.verdicts.iter_mut().zip(&facts.views) {
            if let Some(verdicts) = verdicts {
                verdicts.retain_fresh(&view.externals);
            }
        }
        let groups = self.groups.iter().zip(&facts.views).zip(&self.verdicts);
        groups
            .map(|((group, view), verdicts)| {
                let mut shared = Shared::new(&group.cops, view, facts, self.linter);
                if let Some(verdicts) = verdicts {
                    shared.runs_here(verdicts);
                }
                shared
            })
            .collect()
    }

    /// Does without RuboCop what can be done on the files that it would get now:
    /// leaves out cops that it wouldn't call, and runs those that may run here. With
    /// `compares`, not for files that it gets for a first comparison.
    fn interpret(&self, items: &mut [Item], shared: &[Shared], facts: &Facts, compares: bool) {
        if self.settings.version.is_some() {
            return;
        }
        // For a comparison RuboCop has to run them all.
        let unchecked = self.unchecked(shared, facts);
        let is_first = |group: usize| {
            compares && self.verdicts[group].is_none() && !unchecked[group].is_empty()
        };
        let is_ours = |item: &Item| {
            let is_share = matches!(&item.work, Work::Ask(ask) if ask.part == Part::Share);
            let group = item.group.filter(|_| is_share && item.cops.is_some());
            group.is_some_and(|group| !is_first(group))
        };
        // A cop that remembers other files has to see them all, and none of it shows here.
        let asked = items
            .iter()
            .filter(|item| matches!(item.work, Work::Ask(_)));
        let may_remember =
            self.is_serial && (asked.count() > 1 || self.settings.request.correcting.is_some());
        let places: Vec<usize> = (0..items.len()).filter(|i| is_ours(&items[*i])).collect();
        if places.is_empty() {
            return;
        }
        let file = |i: &usize| {
            let Item { target, cops, .. } = &items[*i];
            Candidate {
                path: &target.path,
                bytes: self.bytes(&items[*i]),
                ruby: target.cops.config.target_ruby(),
                cops: cops.as_deref().unwrap_or_default(),
            }
        };
        let idle = Triggers::new(facts).idle(&places.iter().map(file).collect::<Vec<_>>());

        let jobs = places.into_iter().zip(idle).map(|(place, idle)| {
            let item = &items[place];
            let left = item.cops.iter().flatten();
            let left: Vec<String> = left.filter(|cop| !idle.contains(cop)).cloned().collect();
            let verdicts = self.verdicts_on(item);
            let may = left.iter();
            let may = may.filter(|cop| {
                !may_remember && verdicts.is_some_and(|verdicts| verdicts.allows(cop))
            });
            Job {
                place,
                may: may.cloned().collect(),
                left,
                idle,
                findings: None,
            }
        });
        let mut jobs: Vec<Job> = jobs.collect();
        let cops: BTreeSet<String> = jobs.iter().flat_map(|job| &job.may).cloned().collect();
        if !cops.is_empty() {
            // The configs are the ones that the verdicts are about.
            let key = needed_key(facts);
            let interpreter = Interpreter::of_allowed(&facts.loaded(), &cops, &self.cache, &key);
            let mut jobs: Vec<&mut Job> = jobs.iter_mut().filter(|j| !j.may.is_empty()).collect();
            let targets = jobs.iter().map(|job| items[job.place].target.clone());
            let targets: Vec<Target> = targets.collect();
            let all = interpreter.inspect(&targets, self.settings.request);
            for (job, findings) in jobs.iter_mut().zip(all) {
                let Some(findings) = findings else { continue };
                job.may.retain(|cop| interpreter.has(cop));
                let quiet = findings.quiet(&job.may, "").here;
                job.left.retain(|cop| !quiet.contains(cop));
                job.findings = Some(findings);
            }
        }

        // One team of cops for all files, as RuboCop takes a while to put one together.
        let team: BTreeSet<String> = jobs.iter().flat_map(|job| &job.left).cloned().collect();
        let team: Arc<[String]> = team.into_iter().collect();
        for job in jobs {
            let item = &mut items[job.place];
            let is_done = job.left.is_empty();
            let cops = item.cops.iter().flatten();
            let without_ruby = cops.filter(|cop| is_done || !team.contains(cop)).cloned();
            let (idle, here): (Vec<String>, Vec<String>) =
                without_ruby.partition(|cop| job.idle.contains(cop));
            let quiet = job.findings.as_ref();
            let quiet = quiet.map(|findings| findings.quiet(&here, &item.target.path));
            let block = Block {
                path: item.target.path.clone(),
                idle,
                ..quiet.unwrap_or_default()
            };
            let Work::Ask(ask) = &mut item.work else {
                continue;
            };
            if is_done {
                let ask = ask.clone();
                let block = self.keep(&items[job.place], &ask, block, facts);
                items[job.place].work = Work::Known(Box::new(block));
            } else {
                let verdicts = self.verdicts[item.group.expect("as asked above")].as_ref();
                let why = |cop: String| {
                    let ran = job.findings.as_ref().filter(|_| job.may.contains(&cop));
                    let reason = match (ran, verdicts) {
                        (Some(findings), _) => findings.open_question(&cop),
                        (None, Some(verdicts)) if verdicts.allows(&cop) => {
                            "it may remember other files, and has to see them in order".into()
                        }
                        (None, Some(verdicts)) => verdicts.obstacle(&cop),
                        (None, None) => Verdicts::default().obstacle(&cop),
                    };
                    (cop, reason)
                };
                ask.partly = Some(Partly {
                    team: team.clone(),
                    left: job.left.into_iter().map(why).collect(),
                    block,
                    checked: job.may,
                    findings: job.findings.map(Arc::new),
                });
            }
        }
    }

    /// By group, the cops that nobody has compared yet.
    fn unchecked(&self, shared: &[Shared], facts: &Facts) -> Vec<BTreeSet<String>> {
        let Settings {
            paths,
            options,
            request,
            ..
        } = &self.settings;
        let is_partial = |option: &Vec<String>| matches!(&*option[1], "only" | "except");
        let is_full = paths.iter().all(|path| path == ".")
            && self.settings.changed.is_none()
            && request.stdin.is_none()
            && !(self.is_serial && request.correcting.is_some())
            && self.settings.version.is_none()
            && !options.iter().any(is_partial);
        let groups = shared.iter().zip(&self.verdicts);
        groups
            .map(|(shared, verdicts)| {
                if !is_full || !self.cache.is_on() {
                    return BTreeSet::new();
                }
                let mut cops = shared.candidates(facts);
                let known = verdicts.as_ref().map(|verdicts| &verdicts.by_cop);
                cops.retain(|cop| known.is_none_or(|known| !known.contains_key(cop)));
                cops
            })
            .collect()
    }

    /// Starts a comparison of the two sides, if these cops need one.
    fn check(
        &self,
        candidates: &[BTreeSet<String>],
        items: &[Item],
        facts: &Facts,
    ) -> Option<Check> {
        let cops: BTreeSet<String> = candidates.iter().flatten().cloned().collect();
        if cops.is_empty() {
            return None;
        }
        let concerns = |item: &&(usize, &Item)| {
            let candidates = item.1.group.map(|group| &candidates[group]);
            let mut its = item.1.cops.iter().flatten();
            candidates.is_some_and(|candidates| its.any(|cop| candidates.contains(cop)))
        };
        let files = items.iter().enumerate();
        let files: Vec<(usize, &Item)> = files.collect();
        let files = files.iter().filter(concerns);
        let files = files.map(|(i, item)| (*i, item.target.clone())).collect();
        Some(Check::start(
            facts.loaded(),
            cops,
            files,
            self.settings.request,
        ))
    }

    fn keep_verdicts(&mut self, found: Option<Vec<Verdicts>>, facts: &Facts) {
        for (i, found) in found.into_iter().flatten().enumerate() {
            if found.by_cop.is_empty() {
                continue;
            }
            let mut verdicts = self.verdicts[i].take().unwrap_or_default();
            let externals = facts.views[i].externals.iter();
            let externals = externals.filter(|(cop, _)| found.by_cop.contains_key(*cop));
            let checksums = externals.map(|(cop, checksum)| (cop.clone(), checksum.clone()));
            verdicts.checksums.extend(checksums);
            verdicts.by_cop.extend(found.by_cop);
            self.write_verdicts(i, &verdicts, facts);
            self.verdicts[i] = Some(verdicts);
        }
    }

    fn write_verdicts(&self, group: usize, verdicts: &Verdicts, facts: &Facts) {
        let text = verdicts.write();
        let group = &self.groups[group];
        self.cache.put(&verdicts_key(group, facts), &text);
        let latest = latest_verdicts_key(self.settings.env, &group.digest);
        self.cache.put(&latest, &text);
    }

    /// Every file of the run, with what the cache knows of it.
    fn plan(
        &mut self,
        targets: &[Target],
        facts: &Facts,
        shared: &[Shared],
        project: &mut dyn Project,
    ) -> Result<Vec<Item>, Failed> {
        let group_of = |target: &Target| {
            let mut groups = self.groups.iter();
            groups.position(|g| Arc::ptr_eq(&g.cops, &target.cops))
        };
        let ours = targets.iter().enumerate().map(|(i, target)| Item {
            target: target.clone(),
            native: Some(i),
            group: group_of(target),
            whole: None,
            is_shared: false,
            cops: None,
            text: Text::Original,
            work: Work::Nothing,
        });
        let mut items: Vec<Item> = match &facts.targets {
            None => ours.collect(),
            Some(paths) => {
                let mut ours: HashMap<String, Item> =
                    ours.map(|item| (item.target.path.clone(), item)).collect();
                let mut items = Vec::with_capacity(paths.len());
                let changed = self.settings.changed;
                let is_asked_for = |path: &&String| changed.is_none_or(|set| set.contains(*path));
                for path in paths.iter().filter(is_asked_for) {
                    items.push(match ours.remove(path) {
                        Some(item) => item,
                        None => Item {
                            target: Target {
                                path: path.clone(),
                                cops: project.cops_for(path)?,
                                text: None,
                            },
                            native: None,
                            group: None,
                            whole: None,
                            is_shared: true,
                            cops: None,
                            text: Text::Original,
                            work: Work::Nothing,
                        },
                    });
                }
                items
            }
        };
        self.summary.whole.clear();
        let this = &*self;
        let mut works = Vec::with_capacity(items.len());
        in_parallel(
            &items,
            threads(),
            |_, item| {
                let source = item.native.and_then(|i| this.sources.get(i)?.as_ref());
                let bytes = source.map_or_else(|| this.bytes(item), |text| text.as_bytes().into());
                let whole = match item.group {
                    None => Some("RuboCop plugins added them".to_string()),
                    Some(group) => this.why_whole(item, group, &shared[group], facts, &bytes),
                };
                let (work, cops) = match (&whole, item.group) {
                    (None, Some(group)) => this.look_up_share(item, &shared[group], facts, &bytes),
                    _ => (this.look_up_bytes(item, Part::Whole, facts, &bytes), None),
                };
                (whole, work, cops)
            },
            |index, work| {
                works.push(work.unwrap_or_else(|panic| {
                    let item = &items[index];
                    let work = this.look_up_bytes(item, Part::Whole, facts, &this.bytes(item));
                    (Some(panic.to_string()), work, None)
                }));
                ControlFlow::Continue(())
            },
        );
        for (item, (whole, work, cops)) in items.iter_mut().zip(works) {
            self.summary.note_panic(item, whole.as_ref());
            if let Some(reason) = &whole {
                *self.summary.whole.entry(reason.clone()).or_default() += 1;
            }
            item.is_shared = !matches!(work, Work::Nothing);
            (item.whole, item.work, item.cops) = (whole, work, cops);
        }
        Ok(items)
    }

    /// Why RuboCop has to inspect all of the file, as far as that is known
    /// before either side has looked at it.
    fn why_whole(
        &self,
        item: &Item,
        group: usize,
        shared: &Shared,
        facts: &Facts,
        bytes: &[u8],
    ) -> Option<String> {
        let path = &item.target.path;
        if let Some(reason) = shared.conflict(path) {
            return Some(reason.into());
        }
        let version = self.settings.version?;
        if memmem::find(bytes, b"rubocop").is_some() {
            let number = version.number;
            return Some(format!("directives may mean something else to {number}"));
        }
        let cops = &item.target.cops;
        let (registry, applying) = (cops.config.registry(), cops.for_file(path, &[]));
        let excluded = facts.views[group].enabled.iter().filter(|cop| {
            let applies = registry.index(cop).is_none_or(|id| applying.contains(id));
            !applies && **cop != *SYNTAX && self.linter.has(cop)
        });
        let ours: BTreeSet<&str> = excluded.map(String::as_str).collect();
        let place = facts.places.get(path).and_then(|place| place.split_first());
        let Some((_, theirs)) = place.filter(|(at, _)| **at == group.to_string()) else {
            return Some(DISAGREE.into());
        };
        let theirs = theirs.iter().map(String::as_str).collect();
        let differing: Vec<&str> = ours.symmetric_difference(&theirs).copied().collect();
        match differing[..] {
            [] => None,
            [cop] => Some(format!("{DISAGREE}: {cop}")),
            [cop, ref more @ ..] => Some(format!("{DISAGREE}: {cop} and {} more", more.len())),
        }
    }

    fn bytes(&self, item: &Item) -> Vec<u8> {
        match (&item.target.text, &self.settings.request.stdin) {
            (Some(text), _) => text.as_bytes().into(),
            (None, Some(source)) => source.clone(),
            // Our linter says so if the file can't be read.
            (None, None) => std::fs::read(&item.target.path).unwrap_or_default(),
        }
    }

    /// The file's state, and its cops as `Item::cops` has them.
    fn look_up_share(
        &self,
        item: &Item,
        shared: &Shared,
        facts: &Facts,
        bytes: &[u8],
    ) -> (Work, Option<Vec<String>>) {
        // Which cops another version has for the file is its own to say.
        let is_reference = self.settings.version.is_none();
        if is_reference && !shared.has_work(&item.target, bytes, self.only_ours) {
            return (Work::Nothing, None);
        }
        let work = self.look_up_bytes(item, Part::Share, facts, bytes);
        // Also for a comparison, which needs results of cops without a verdict.
        let has_verdicts = |group: usize| {
            self.verdicts[group].as_ref().is_some_and(|verdicts| {
                let mut externals = facts.views[group].externals.keys();
                externals.all(|cop| verdicts.by_cop.contains_key(cop))
            })
        };
        let matters = matches!(work, Work::Ask(_)) || !item.group.is_some_and(has_verdicts);
        let cops = (is_reference && matters).then(|| shared.known_cops(&item.target, bytes));
        (work, cops.flatten())
    }

    fn verdicts_on(&self, item: &Item) -> Option<&Verdicts> {
        self.verdicts[item.group?].as_ref()
    }

    fn look_up(&self, item: &Item, part: Part, facts: &Facts) -> Work {
        self.look_up_bytes(item, part, facts, &self.bytes(item))
    }

    fn look_up_bytes(&self, item: &Item, part: Part, facts: &Facts, bytes: &[u8]) -> Work {
        let none = BTreeMap::new();
        let externals = item
            .group
            .map_or(&none, |group| &facts.views[group].externals);
        let content = Digest::default().add(bytes).text();
        let mut key = Digest::default();
        key.add(&self.context)
            .add(&facts.code)
            .add(&item.target.path)
            .add(&content);
        match item.group {
            Some(group) => key.add(&self.groups[group].digest),
            None => key.add(config_digest(&item.target.cops.config)),
        };
        let config = &item.target.cops.config;
        let views = match item.group {
            Some(group) => &facts.views[group..=group],
            None => &facts.views,
        };
        for gem in views.iter().flat_map(|view| &view.needs) {
            key.add(gem).add(format!("{:?}", config.locked(gem)));
        }
        if part == Part::Whole {
            key.add("whole");
            // Files of a group that only RuboCop knows could depend on any.
            for (cop, checksum) in facts.views.iter().flat_map(|view| &view.externals) {
                key.add(cop).add(checksum);
            }
        }
        let key = key.text();
        let record = self
            .cache
            .get_result(&key)
            .and_then(|text| Record::read(&text));
        // What ran here counts for as long as the verdict on it does.
        let record = record.filter(|record| {
            let verdicts = self.verdicts_on(item);
            let mut here = record.here().iter();
            here.all(|cop| {
                record.is_stale(cop, externals)
                    || verdicts.is_some_and(|verdicts| verdicts.allows(cop))
            })
        });
        let record = record.unwrap_or_default();
        let applicable = externals.iter().filter(|(cop, _)| {
            let applies = || route::may_apply(&item.target, cop);
            part == Part::Share && (self.settings.version.is_some() || applies())
        });
        match record.missing(&part, applicable) {
            None => record
                .into_block()
                .map_or(Work::Nothing, |block| Work::Known(Box::new(block))),
            Some(part) => Work::Ask(Box::new(Ask {
                part,
                key,
                content,
                record,
                partly: None,
            })),
        }
    }

    /// Sends a round of work, if there is any. Answers come in any order.
    fn ask<'i>(&mut self, items: impl IntoIterator<Item = &'i Item>) -> Result<Answers, Failed> {
        let mut text = String::new();
        for item in items {
            if let Work::Ask(ask) = &item.work {
                self.summary.inspected += 1;
                question(&mut text, item, ask);
            }
        }
        self.send(&text)
    }

    fn send(&mut self, text: &str) -> Result<Answers, Failed> {
        if text.is_empty() {
            return Ok(None);
        }
        let is_serial = self.is_serial;
        let child = self.child.as_mut().expect("started for the work");
        let order = if is_serial { "serial\n" } else { "" };
        child
            .ask(&format!("{order}{text}"))
            .map_err(Failed::RuboCop)?;
        let files = if is_serial { 1 } else { text.lines().count() };
        let workers = child.workers(files);
        let most = |workers: &Option<Workers>| workers.as_ref().map(|it| it.count);
        if most(&workers) > most(&self.summary.workers) {
            self.summary.workers = workers;
        }
        Ok(Some(HashMap::new()))
    }

    /// Waits for RuboCop's answer on a file.
    fn hear(&mut self, answers: &mut Answers, item: &Item) -> Result<Block, Failed> {
        let child = self.child.as_mut().expect("started for the work");
        let answers = answers.as_mut().expect("there was something to ask");
        loop {
            if let Some(mut block) = answers.remove(&*item.id()) {
                block.path.clone_from(&item.target.path);
                return Ok(block);
            }
            match child.next().map_err(Failed::RuboCop)? {
                Some(block) => answers.insert(block.path.clone(), block),
                None => return Err(Failed::RuboCop(child.garbled())),
            };
        }
    }

    /// The same, and keeps it for the next run.
    fn answer(
        &mut self,
        answers: &mut Answers,
        item: &Item,
        ask: &Ask,
        facts: &Facts,
    ) -> Result<Block, Failed> {
        let mut block = self.hear(answers, item)?;
        if let Some(partly) = &ask.partly {
            if let Some(findings) = &partly.findings {
                let asked = partly.checked.iter();
                let asked = asked.filter(|cop| partly.team.contains(cop)).cloned();
                let asked: Vec<String> = asked.collect();
                let found = interpret::disagreements(&asked, findings, &block);
                self.demote(item, found, facts);
            }
            block.here.clone_from(&partly.block.here);
            block.idle.clone_from(&partly.block.idle);
            block.allowed.extend(partly.block.allowed.iter().cloned());
        }
        Ok(self.keep(item, ask, block, facts))
    }

    /// Takes back that cops may run here, now that RuboCop has said otherwise.
    fn demote(&mut self, item: &Item, cops: Vec<(String, Verdict)>, facts: &Facts) {
        let Some(group) = item.group else { return };
        let Some(verdicts) = &self.verdicts[group] else {
            return;
        };
        let wrong = cops.into_iter().filter(|(cop, _)| verdicts.allows(cop));
        let wrong: Vec<(String, Verdict)> = wrong.collect();
        if !wrong.is_empty() {
            let mut verdicts = verdicts.clone();
            verdicts.by_cop.extend(wrong);
            self.write_verdicts(group, &verdicts, facts);
            self.verdicts[group] = Some(verdicts);
        }
    }

    /// Adds a file's results to what was known of it, and keeps all for the next run.
    fn keep(&self, item: &Item, ask: &Ask, block: Block, facts: &Facts) -> Block {
        let none = BTreeMap::new();
        let checksums = item
            .group
            .map_or(&none, |group| &facts.views[group].externals);
        let mut record = ask.record.clone();
        record.update(&ask.part, block, checksums);
        // The cops may have read a later version of the file.
        let is_same = || Digest::default().add(self.bytes(item)).text() == ask.content;
        if self.cache.is_on()
            && !self.without_ruby
            && !item.text.is_passing()
            && let Some(text) = record.write()
            && is_same()
        {
            self.cache.put_result(&ask.key, &text);
        }
        record.into_block().expect("just updated")
    }

    fn round_is_over(&mut self, answers: &Answers) -> Result<(), Failed> {
        let (Some(answers), Some(child)) = (answers, &mut self.child) else {
            return Ok(());
        };
        match child.next().map_err(Failed::RuboCop)? {
            None if answers.is_empty() => Ok(()),
            _ => Err(Failed::RuboCop(child.garbled())),
        }
    }

    /// One report of both sides' results, if they add up. `report` is our linter's, if
    /// it had the file.
    fn settle(
        &mut self,
        item: &Item,
        block: Option<Block>,
        shared: &[Shared],
        facts: &Facts,
        report: Option<FileReport>,
    ) -> Settled {
        let Some(mut report) = report else {
            let report = OnlyHere::default().beside(block.unwrap_or_default());
            return Settled::Done(report);
        };
        self.summary.note_panic(item, report.unsupported.as_ref());
        let shared = &shared[item.group.expect("our linter's files have one")];
        let only_here = self.only_here(facts);
        if item.whole.is_some() {
            let warnings = match self.settings.version {
                Some(_) => Vec::new(),
                None => std::mem::take(&mut report.warnings),
            };
            let mut ours = OnlyHere::of(report, &only_here, item);
            ours.report.warnings = warnings;
            return Settled::Done(ours.beside(block.unwrap_or_default()));
        }
        if let Some(reason) = why_again(&report, block.as_ref(), shared, facts, &only_here) {
            *self.summary.whole.entry(reason).or_default() += 1;
            return Settled::Again(OnlyHere::of(report, &only_here, item));
        }
        fail_for_handing_over(&mut report, &only_here, item);
        self.join(&mut report, item, block, facts);
        report.judge_directives(&|_| true, false);
        Settled::Done(report)
    }

    /// Adds RuboCop's part of the file to ours.
    fn join(&self, report: &mut FileReport, item: &Item, block: Option<Block>, facts: &Facts) {
        let is_parsed = block.as_ref().is_some_and(|block| block.is_parsed);
        let is_dropped =
            |cop: &str| facts.changed.contains_key(cop) || (is_parsed && cop == SYNTAX);
        report.offenses.retain(|offense| !is_dropped(&offense.cop));
        report.allowed.retain(|(cop, _)| !is_dropped(cop));
        if let Some(block) = block {
            report.offenses.extend(block.offenses);
            report.allowed.extend(block.allowed);
            report.errors.extend(block.errors);
            report.warnings.extend(block.warnings);
        }
        if !report.offenses.is_empty() && report.text.is_empty() {
            let source = Source::new(item.target.path.as_str(), self.bytes(item));
            report.text = source.map_or(String::new(), |source| source.text().into());
        }
    }

    /// The cops that exist only in Rust, which RuboCop can't stand in for.
    fn only_here(&self, facts: &Facts) -> Vec<String> {
        let plugins = self.linter.plugins();
        let cops = plugins.iter().flat_map(|plugin| &plugin.cops);
        cops.map(|(cop, _)| cop)
            .filter(|cop| !facts.registry.contains(*cop))
            .cloned()
            .collect()
    }
}

enum Settled {
    Done(FileReport),
    /// RuboCop has to inspect all of the file, and this is to go beside it.
    Again(OnlyHere),
}

/// Whether RuboCop would inspect one file after the other, as its `parallel_by_default!`
/// and `run_in_parallel?` say. Then its cops may remember earlier files, so they have to
/// see the same ones in the same order.
fn is_serial(settings: &Settings<'_>, facts: &Facts) -> bool {
    let Some(harmless) = &facts.parallel_with else {
        return false;
    };
    let is_default = settings.given.iter().all(|key| harmless.contains(key))
        && settings.config.all_cops("UseCache") != Some(&Value::Bool(false));
    !is_default && !settings.parallel
}

/// Why RuboCop has to inspect all of the file, now that both sides have looked at it.
fn why_again(
    report: &FileReport,
    block: Option<&Block>,
    shared: &Shared,
    facts: &Facts,
    only_here: &[String],
) -> Option<String> {
    let parsed = block.filter(|block| block.is_parsed);
    let rubocop_rejects =
        parsed.map(|block| block.offenses.iter().any(|offense| *offense.cop == *SYNTAX));
    if let Some(reason) = &report.unsupported {
        Some(format!("RustyCop can't read them: {reason}"))
    } else if rubocop_rejects.is_some_and(|rejects| rejects != report.has_syntax_error()) {
        Some("it and RustyCop disagree on whether they parse".into())
    } else if report.has_syntax_error() && parsed.is_none() && shared.has_other_parser {
        Some("they have a syntax error, for a Ruby that another parser reads".into())
    } else if report.unjudged.is_some() && !shared.same_registry {
        Some("their directives may name cops that only RuboCop knows".into())
    } else {
        let is_answered = |cop: &str| {
            facts.changed.contains_key(cop) || only_here.iter().any(|known| known == cop)
        };
        let mut left = report.handed_over.iter();
        left.find(|left| !is_answered(&left.cop))
            .map(|left| format!("{} left them to RuboCop: {}", left.cop, left.reason))
    }
}

/// What cops that exist only in Rust say of a file that is otherwise RuboCop's alone.
#[derive(Default)]
struct OnlyHere {
    cops: Vec<String>,
    report: FileReport,
    /// Errors for the case that RuboCop can read the file, as we can't.
    unread: Vec<String>,
}

impl OnlyHere {
    fn of(mut report: FileReport, cops: &[String], item: &Item) -> Self {
        let reason = match &report.unsupported {
            Some(reason) => Some(reason.as_str()),
            None => report
                .has_syntax_error()
                .then_some("it has a syntax error here"),
        };
        let unread = reason.map_or_else(Vec::new, |reason| {
            let why = format!("only RuboCop can read it: {reason}");
            let cops = cops
                .iter()
                .filter(|cop| route::may_apply(&item.target, cop));
            cops.map(|cop| failed(cop, &item.target.path, &why))
                .collect()
        });
        fail_for_handing_over(&mut report, cops, item);
        let is_kept = |cop: &str| cops.iter().any(|known| known == cop);
        report.offenses.retain(|offense| is_kept(&offense.cop));
        report.allowed.retain(|(cop, _)| is_kept(cop));
        let errors = std::mem::take(&mut report.errors).into_iter();
        let is_theirs = |error: &String| cops.iter().any(|cop| error.starts_with(&failure(cop)));
        Self {
            cops: cops.to_vec(),
            report: FileReport {
                offenses: report.offenses,
                allowed: report.allowed,
                text: report.text,
                errors: errors.filter(is_theirs).collect(),
                ..FileReport::default()
            },
            unread,
        }
    }

    fn beside(self, mut block: Block) -> FileReport {
        let Self {
            cops,
            mut report,
            unread,
        } = self;
        accept_directives(&mut block, &cops, &report.offenses);
        if !block.offenses.iter().any(|offense| *offense.cop == *SYNTAX) {
            report.errors.extend(unread);
        }
        report.offenses.extend(block.offenses);
        report.allowed.extend(block.allowed);
        report.errors.extend(block.errors);
        report.warnings.extend(block.warnings);
        report.text = block.source.unwrap_or(report.text);
        report
    }
}

/// Takes back what RuboCop says of directives because it doesn't know `cops`, or what
/// they `found`.
fn accept_directives(block: &mut Block, cops: &[String], found: &[Offense]) {
    let is_ours = |name: &str| {
        let in_department = |cop: &String| department_of(cop) == Some(name);
        cops.iter().any(|cop| cop == name || in_department(cop))
    };
    let covered = found.iter().filter(|offense| offense.suppressed.is_some());
    let covered: Vec<&str> = covered.map(|offense| &*offense.cop).collect();
    let is_needed = |described: &str| {
        let name = described.split('`').nth(1);
        if described == "all cops" {
            return !covered.is_empty();
        }
        if described.ends_with("` department") {
            return covered.iter().any(|cop| department_of(cop) == name);
        }
        name.is_some_and(is_ours)
    };
    let source = block.source.as_deref().unwrap_or_default();
    block.offenses.retain_mut(|offense| match &*offense.cop {
        "Lint/CopDirectiveSyntax" => {
            let name = offense.message.strip_prefix("Unknown cop name `");
            let name = name.and_then(|rest| rest.split('`').next());
            !name.is_some_and(is_ours)
        }
        "Migration/DepartmentName" => {
            let (at, length) = (offense.at.begin_pos, offense.at.length());
            let name = source.chars().skip(at as usize).take(length as usize);
            !is_ours(&name.collect::<String>())
        }
        REDUNDANT_DISABLE => {
            const START: &str = "Unnecessary disabling of ";
            let list = offense.message.strip_prefix(START);
            let Some(list) = list.and_then(|list| list.strip_suffix('.')) else {
                return true;
            };
            let left: Vec<&str> = list.split(", ").filter(|cop| !is_needed(cop)).collect();
            let is_any_left = !left.is_empty();
            offense.message = format!("{START}{}.", left.join(", "));
            is_any_left
        }
        _ => true,
    });
}

/// Nobody can take a file from a cop that RuboCop lacks, so the run fails.
fn fail_for_handing_over(report: &mut FileReport, only_here: &[String], item: &Item) {
    for left in std::mem::take(&mut report.handed_over) {
        if only_here.iter().any(|cop| **cop == *left.cop) {
            let why = format!(
                "RuboCop lacks the cop, which left the file to it: {}",
                left.reason
            );
            report
                .errors
                .push(failed(&left.cop, &item.target.path, &why));
        }
    }
}

/// For when RuboCop asks us, so that nothing can be left to it.
pub(crate) fn fail_for_leaving(report: &mut FileReport, path: &str) {
    report.errors.extend(report.unsupported.take());
    for left in std::mem::take(&mut report.handed_over) {
        report.errors.push(failed(&left.cop, path, &left.reason));
    }
}

fn threads() -> usize {
    std::thread::available_parallelism().map_or(1, usize::from)
}

fn question(text: &mut String, item: &Item, ask: &Ask) {
    let path = item.target.path.as_str();
    let id = item.id();
    let mut line: Vec<&str> = match (&item.text, &item.target.text) {
        (Text::Original, _) | (_, None) => Vec::new(),
        (_, Some(corrected)) => vec!["version", &id, path, corrected],
    };
    let passes = item.text.is_passing();
    let partly = ask.partly.as_ref();
    let is_less = |block: &Block| passes || !block.here.is_empty() || !block.idle.is_empty();
    let (mode, cops) = match (partly.filter(|partly| is_less(&partly.block)), &ask.part) {
        (Some(partly), _) => ("some", &partly.team[..]),
        (None, Part::Some(cops)) => ("some", &cops[..]),
        (None, Part::Whole) => ("whole", &[][..]),
        (None, Part::Share) => ("share", &[][..]),
    };
    line.push(mode);
    if line.len() == 1 {
        line.push(path);
    }
    wire::line(
        text,
        line.into_iter().chain(cops.iter().map(String::as_str)),
    );
}

/// How an error about a cop starts, as in RuboCop.
fn failure(cop: &str) -> String {
    format!("An error occurred while {cop} cop ")
}

fn failed(cop: &str, path: &str, why: &str) -> String {
    format!("{}was inspecting {path}.\n{why}", failure(cop))
}

/// What `Verdicts` hold for.
fn verdicts_key(group: &Group, facts: &Facts) -> String {
    let mut digest = Digest::default();
    digest.add("verdicts").add(env!("CARGO_PKG_VERSION"));
    digest.add(RUBOCOP_VERSION).add(SHIM).add(ALLOWED);
    digest.add(&facts.code).add(&group.digest).text()
}

/// What `Needed` holds for.
fn needed_key(facts: &Facts) -> String {
    let mut digest = Digest::default();
    digest.add("needed").add(env!("CARGO_PKG_VERSION"));
    digest.add(RUBOCOP_VERSION).add(&facts.code).text()
}

/// Where the last verdicts for a config are, for when there are no `Facts`.
fn latest_verdicts_key(env: &Env, config: &str) -> String {
    let mut digest = Digest::default();
    digest.add("latest verdicts").add(env!("CARGO_PKG_VERSION"));
    digest.add(&env.cwd).add(config).text()
}

/// What the last full run has shown of the cops under this config.
pub(crate) fn latest_verdicts(
    config: &Config,
    env: &Env,
    cache: Option<bool>,
    cache_root: Option<&str>,
) -> Option<Verdicts> {
    let cache = Cache::new(config, env, cache, cache_root);
    let key = latest_verdicts_key(env, &config_digest(config));
    Verdicts::read(&cache.get(&key)?)
}

/// The version to expect of the project's RuboCop.
fn version(settings: &Settings<'_>) -> &'static str {
    settings.version.map_or(RUBOCOP_VERSION, |v| v.number)
}

/// What we make of a config, for another version to compare with its own view.
fn reading(config: &Config) -> String {
    let mut all = Map::new();
    let (major, minor) = config.target_ruby();
    let targets = format!("{major}.{minor} {:.1}", config.target_rails());
    all.insert("targets", Value::Str(targets));
    let all_cops = config.section("AllCops").cloned().unwrap_or_default();
    all.insert("AllCops", Value::Map(all_cops));
    for cop in config.registry().names() {
        all.insert(cop, Value::Map(config.options(cop)));
    }
    yaml::emit(&all)
}

fn config_digest(config: &Config) -> String {
    let mut digest = Digest::default();
    digest.add(config.path()).add(config.base_dir());
    digest.add(format!(
        "{:?} {}",
        config.target_ruby(),
        config.target_rails()
    ));
    digest.add(config.to_yaml());
    digest.text()
}

/// Whether config loads Ruby code, which may bring cops and files that we don't
/// know of.
pub(crate) fn has_ruby_code(config: &Config, linter: &dyn Linter) -> bool {
    let ported = linter.plugins();
    let is_ported = |name: &str| ported.iter().any(|plugin| plugin.name == name);
    config
        .extensions()
        .iter()
        .any(|extension| !is_ported(&extension.name))
}

/// Config that we don't act on and RuboCop does.
pub(crate) fn needs_all_of_rubocop(config: &Config) -> Option<&'static str> {
    let is_on = config.all_cops("UseProjectIndex") == Some(&Value::Bool(true));
    is_on.then_some("`AllCops/UseProjectIndex`")
}
