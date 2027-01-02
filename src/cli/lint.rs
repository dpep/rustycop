//! Between the command line and the engine: one file in, its offenses out.

use crate::config::{CopMask, CopSet, PluginConfig, Value};
use crate::cop::{Allowed, CopDef, Fixer, Plugin, Severity};
use crate::directive::{Directives, Found, Judge, REDUNDANT_DISABLE, redundant};
use crate::engine::{
    ActiveCop, CopError, Correcting, Correction, Edit, Failure, HandedOver, Location, Panic, Plans,
    Report, Round, Worker, guarded, in_parallel,
};
use crate::source::{Source, Span};
use crate::tree::{Ast, Kind, Part};
use crate::versions::Release;
use rustc_hash::FxHashMap;
use std::collections::BTreeSet;
use std::ops::ControlFlow;
use std::sync::Arc;

pub(crate) const SYNTAX: &str = "Lint/Syntax";
const SCRIPT_PERMISSION: &str = "Lint/ScriptPermission";

/// A file to lint.
#[derive(Clone, Debug)]
pub(crate) struct Target {
    /// Absolute.
    pub(crate) path: String,
    /// The config that applies to it, and the cops that config and command line
    /// select. Files under one config share it.
    pub(crate) cops: Arc<CopSet>,
    /// In place of what is on disk.
    pub(crate) text: Option<Arc<str>>,
}

/// What is the same for every file.
#[derive(Clone, Debug, Default)]
pub(crate) struct Request {
    /// The source of the only target, which may not exist on disk.
    pub(crate) stdin: Option<Vec<u8>>,
    /// Report what directives suppress as if they weren't there.
    pub(crate) ignore_directives: bool,
    /// Look for redundant directives where config has that cop on.
    pub(crate) check_directives: bool,
    /// `--except`, qualified.
    pub(crate) except: Vec<String>,
    /// Correct the files, as far as we can. Nothing is written.
    pub(crate) correcting: Option<Correcting>,
    /// No other linter adds to the reports, so directives can be judged, and removed.
    pub(crate) is_alone: bool,
}

pub(crate) trait Linter: Sync {
    /// Whether it has this cop.
    fn has(&self, cop: &str) -> bool;

    /// What its plugins add to config.
    fn plugins(&self) -> Arc<[PluginConfig]> {
        Arc::default()
    }

    /// For a cop that it has in place of one of the project's gems.
    fn release_of(&self, _cop: &str) -> Option<Release<'_>> {
        None
    }

    /// Lints the targets in any order, and hands each report over in the order
    /// of `targets`, as early as it can. Stops when `each` breaks.
    ///
    /// # Errors
    /// When the run can't go on, in words: a file can't be read, or a cop
    /// rejects its config.
    fn lint(
        &self,
        targets: &[Target],
        request: &Request,
        each: &mut dyn FnMut(usize, FileReport) -> ControlFlow<()>,
    ) -> Result<(), String>;
}

/// What linting one file found.
#[derive(Debug, Default)]
pub(crate) struct FileReport {
    /// Suppressed ones included, in any order.
    pub(crate) offenses: Vec<Offense>,
    /// What cops noted of settings that would have allowed the file, once per cop.
    pub(crate) allowed: Vec<(Arc<str>, Allowed)>,
    /// Cops that left the file to RuboCop. They have an unknown note in `allowed`.
    pub(crate) handed_over: Vec<HandedOver>,
    /// Cops that we lack and only a directive in the file switches on. If RuboCop runs, it
    /// has them as part of its share.
    pub(crate) switched_on: Vec<String>,
    /// The source that positions refer to, except those of corrected offenses. Empty
    /// without offenses.
    pub(crate) text: String,
    /// Cops that failed, in words.
    pub(crate) errors: Vec<String>,
    /// For stderr: directives that name cops badly.
    pub(crate) warnings: Vec<String>,
    /// Why only RuboCop can inspect the file, if so.
    pub(crate) unsupported: Option<String>,
    /// The file's directives, if `Lint/RedundantCopDisableDirective` is on.
    pub(crate) unjudged: Option<Box<Unjudged>>,
    /// The text without the redundant ones, if they are to be removed and can be.
    pub(crate) cleaned: Option<Arc<str>>,
    /// The file's new text. `offenses` are what is left in it, and what was corrected.
    pub(crate) rewrite: Option<Rewrite>,
    /// Why RuboCop has to correct the file. The report is then of the file as it was.
    pub(crate) left: Option<String>,
}

/// A corrected file.
#[derive(Debug)]
pub(crate) struct Rewrite {
    pub(crate) original: Vec<u8>,
    pub(crate) new: Vec<u8>,
    /// What each round made of it, unless that was RuboCop.
    pub(crate) versions: Vec<Arc<str>>,
}

/// Cops that correct what they don't call correctable.
const QUIET_ABOUT_CORRECTING: [&str; 3] = [
    SCRIPT_PERMISSION,
    "Style/BisectedAttrAccessor",
    "Style/Copyright",
];

/// Why RuboCop has to correct a file with these offenses, if they are what is left
/// after our own corrections.
pub(crate) fn left_to_correct(offenses: &[Offense], correcting: Correcting) -> Option<String> {
    // It corrects nothing in a file that doesn't parse.
    if offenses.iter().any(|offense| *offense.cop == *SYNTAX) {
        return None;
    }
    let offense = offenses.iter().find(|o| is_left(o, correcting))?;
    Some(format!("{} corrects them", offense.cop))
}

fn is_left(offense: &Offense, correcting: Correcting) -> bool {
    let is_safe = || offense.correction.as_ref().is_none_or(|fix| fix.safe);
    let is_corrected = offense.correctable && (correcting == Correcting::All || is_safe());
    offense.corrected.is_none()
        && offense.suppressed.is_none()
        && (is_corrected || QUIET_ABOUT_CORRECTING.contains(&&*offense.cop))
}

impl FileReport {
    /// Adds the offenses of `Lint/RedundantCopDisableDirective`, which judges
    /// the other cops' work and so comes last. `ran` tells whether a cop that
    /// should run on the file did, and `may_have_unknown_cops` whether config
    /// may mean more cops than our registry has.
    pub(crate) fn judge_directives(
        &mut self,
        ran: &dyn Fn(&str) -> bool,
        may_have_unknown_cops: bool,
    ) {
        if let Some(unjudged) = self.unjudged.take()
            && let Err(panic) = guarded(|| unjudged.judge(self, ran, may_have_unknown_cops))
        {
            let path = unjudged.source.path();
            self.errors.push(format!(
                "An error occurred while {REDUNDANT_DISABLE} cop was inspecting {path}.\n{panic}"
            ));
        }
    }

    /// For a file that we gave up on, so that nothing is known of it.
    fn panicked(panic: &Panic) -> Self {
        Self {
            unsupported: Some(panic.to_string()),
            ..Self::default()
        }
    }

    /// The text to go on from, if only directives are left to correct. Then just the
    /// corrected offenses stay, as in RuboCop's `add_redundant_disables`.
    pub(crate) fn remove_directives(&mut self, correcting: Correcting) -> Option<Arc<str>> {
        if !self.errors.is_empty() {
            return None;
        }
        let cleaned = self.cleaned.take()?;
        let (removed, others): (Vec<Offense>, Vec<Offense>) = std::mem::take(&mut self.offenses)
            .into_iter()
            .partition(|offense| {
                *offense.cop == *REDUNDANT_DISABLE
                    && offense.corrected.is_none()
                    && is_left(offense, correcting)
            });
        if left_to_correct(&others, correcting).is_some() {
            self.offenses = others.into_iter().chain(removed).collect();
            return None;
        }
        let line = |offense: &Offense| -> Arc<str> {
            let index = offense.at.start_line as usize - 1;
            self.text.split('\n').nth(index).unwrap_or_default().into()
        };
        let removed: Vec<Offense> = removed
            .into_iter()
            .map(|offense| Offense {
                corrected: Some(line(&offense)),
                ..offense
            })
            .collect();
        let corrected = others.into_iter().filter(|o| o.corrected.is_some());
        self.offenses = corrected.chain(removed).collect();
        Some(cleaned)
    }

    /// Whether the cop is among `errors`.
    pub(crate) fn crashed(&self, cop: &str) -> bool {
        let start = format!("An error occurred while {cop} cop ");
        self.errors.iter().any(|error| error.starts_with(&start))
    }

    /// Whether the parser rejected the file.
    pub(crate) fn has_syntax_error(&self) -> bool {
        self.offenses.iter().any(|offense| *offense.cop == *SYNTAX)
    }
}

/// Lines where a comment switches a cop off, both ends included.
#[derive(Debug, PartialEq)]
pub(crate) struct SwitchedOff {
    pub(crate) first: u32,
    /// `None` for the end of the file.
    pub(crate) last: Option<u32>,
    pub(crate) by: String,
    /// The comment's.
    pub(crate) line: u32,
}

/// The cops that a file's comments switch on, and where they switch `cop` off.
/// Nothing if the file can't be read.
pub(crate) fn switched_off(
    path: &str,
    bytes: Vec<u8>,
    cops: &CopSet,
    cop: &str,
) -> (Vec<String>, Vec<SwitchedOff>) {
    guarded(|| read_switched_off(path, bytes, cops, cop)).unwrap_or_default()
}

fn read_switched_off(
    path: &str,
    bytes: Vec<u8>,
    cops: &CopSet,
    cop: &str,
) -> (Vec<String>, Vec<SwitchedOff>) {
    let mut worker = Worker::default();
    let failure = worker
        .parse(path, bytes, cops.config.target_ruby(), false)
        .err();
    if matches!(
        failure,
        Some(Failure::Unsupported(_) | Failure::Unreadable(_))
    ) {
        return Default::default();
    }
    let ast = worker.ast();
    let statement_end = |line| {
        failure
            .is_none()
            .then(|| statement_end(ast, line))
            .flatten()
    };
    let text = ast.source().text();
    let directives = Directives::new(text, ast.comments(), path, cops, &statement_end);
    let off = directives
        .switching_off(cop)
        .map(|(first, last, directive)| SwitchedOff {
            first,
            last,
            by: directive.written(text).into(),
            line: directive.comment.line,
        });
    (directives.opted_in().to_vec(), off.collect())
}

/// What it takes to judge a file's directives once the offenses are known.
#[derive(Debug)]
pub(crate) struct Unjudged {
    source: Source,
    directives: Directives,
    cops: Arc<CopSet>,
    /// The cops that apply to the file.
    mask: CopMask,
    except: Vec<String>,
    ignore_directives: bool,
    /// Unless the text can't be corrected here.
    correcting: Option<Correcting>,
}

#[derive(Clone, Debug)]
pub(crate) struct Offense {
    pub(crate) cop: Arc<str>,
    /// As the cop words it, without its name.
    pub(crate) message: String,
    pub(crate) severity: Severity,
    pub(crate) at: Location,
    /// A directive covers it, with the reason it gives.
    pub(crate) suppressed: Option<Option<String>>,
    pub(crate) correctable: bool,
    /// For a corrected one, its line of code, which may no longer be in the file.
    pub(crate) corrected: Option<Arc<str>>,
    pub(crate) correction: Option<Correction>,
}

impl Offense {
    /// To RuboCop two offenses are equal if these are, whatever their length. It keeps
    /// the first.
    pub(crate) fn identity(&self) -> (u32, u32, &str, &str, Severity) {
        let at = (self.at.start_line, self.at.start_column);
        (at.0, at.1, &self.cop, &self.message, self.severity)
    }
}

/// One file for `Native::inspect`.
pub(crate) struct File<'f> {
    /// Absolute, or `NO_FILE`.
    pub(crate) path: &'f str,
    pub(crate) cops: &'f Arc<CopSet>,
    pub(crate) bytes: Vec<u8>,
    pub(crate) ignore_directives: bool,
    pub(crate) correcting: Option<Correcting>,
}

/// What the cops, or the parser, say of one file.
#[derive(Default)]
pub(crate) struct Inspected {
    pub(crate) report: Report,
    /// Why there was nothing for cops to look at.
    pub(crate) failure: Option<Failure>,
    directives: Directives,
    /// The cops that apply to the file.
    mask: CopMask,
}

/// Runs cops in this process.
pub(crate) struct Native {
    cops: FxHashMap<String, CopDef>,
    plugins: Arc<[PluginConfig]>,
    threads: usize,
}

impl Native {
    pub(crate) fn new(cops: impl IntoIterator<Item = CopDef>) -> Self {
        let cops = cops.into_iter().map(|cop| (cop.name.to_string(), cop));
        Self {
            cops: cops.collect(),
            plugins: Arc::default(),
            threads: std::thread::available_parallelism().map_or(1, usize::from),
        }
    }

    /// The built-in cops and those of plugins, which win over built-in ones of
    /// the same name.
    pub(crate) fn with_plugins(plugins: Vec<Plugin>) -> Self {
        let configs = plugins.iter().map(Plugin::config).collect();
        let cops = plugins.into_iter().flat_map(|plugin| plugin.cops);
        Self {
            plugins: configs,
            ..Self::new(crate::cops::all().into_iter().chain(cops))
        }
    }

    /// The cops config turns on, and those this file's directives do. Paths
    /// are left to the file's mask, so that files can share a plan.
    fn build(&self, cops: &CopSet, opted_in: &[String]) -> Result<Vec<ActiveCop>, String> {
        let config = &cops.config;
        let ruby = config.target_ruby();
        let id = |def: &CopDef| config.registry().index(&def.name);
        let known = self.cops.values().filter_map(|def| Some((id(def)?, def)));
        let mut known: Vec<(usize, &CopDef)> = known.collect();
        known.sort_unstable_by_key(|(id, _)| *id);
        let mut active = Vec::new();
        // The registry has RuboCop's limits, and what a gem made of them. Those of other cops only
        // the cop knows.
        let supports = |def: &CopDef| match config.registry().info(&def.name) {
            Some(info) if info.min_ruby.is_some() || info.max_ruby.is_some() => info.supports(ruby),
            _ => def.meta.supports(ruby),
        };
        for (id, def) in known {
            let name = &*def.name;
            let opted_in = opted_in.iter().any(|cop| cop == name);
            if opted_in || (cops.is_enabled(name) && supports(def)) {
                let cop = ActiveCop::new(id, def, &config.cop(name));
                active.push(cop.map_err(|error| format!("{name}: {error}"))?);
            }
        }
        Ok(active)
    }

    /// Lints one file's bytes, directives and paths considered.
    ///
    /// # Errors
    /// When a cop rejects its config, in words.
    pub(crate) fn inspect(
        &self,
        worker: &mut Worker,
        plans: &Plans<usize>,
        file: File<'_>,
    ) -> Result<Inspected, String> {
        let File { path, cops, .. } = file;
        let ruby = cops.config.target_ruby();
        let key = Arc::as_ptr(cops) as usize;
        // A cop that rejects its config says so below, if the file parses.
        let usual = plans.get(&key, &[], || self.build(cops, &[]));
        let tokens = usual.is_ok_and(|plan| plan.wants_tokens);
        let failure = worker.parse(path, file.bytes, ruby, tokens).err();
        let unreadable = matches!(
            failure,
            Some(Failure::Unsupported(_) | Failure::Unreadable(_))
        );
        if unreadable {
            let report = failure
                .as_ref()
                .and_then(|failure| worker.failed(failure, ruby, &|_, _, _| false));
            return Ok(Inspected {
                report: report.unwrap_or_default(),
                failure,
                ..Inspected::default()
            });
        }

        let ast = worker.ast();
        let parsed = failure.is_none();
        let statement_end = |line| parsed.then(|| statement_end(ast, line)).flatten();
        let text = ast.source().text();
        // To RuboCop, a file that doesn't parse has no comments.
        let comments = if parsed { ast.comments() } else { &[] };
        let directives = Directives::new(text, comments, path, cops, &statement_end);
        let suppresses = |cop: &str, first, last| {
            !file.ignore_directives && directives.suppresses(cop, first, last)
        };
        let mask = cops.for_file(path, directives.opted_in());
        // The first phase of a todo run has only `Layout/LineLength`.
        let reports_syntax = || {
            let syntax = cops.config.registry().index(SYNTAX);
            syntax.is_none_or(|id| mask.contains(id))
        };
        let report = match &failure {
            Some(_) if !reports_syntax() => Report::default(),
            Some(failure) => worker
                .failed(failure, ruby, &suppresses)
                .unwrap_or_default(),
            None => {
                let opted_in = directives.opted_in();
                let plan = plans.get(&key, opted_in, || self.build(cops, opted_in))?;
                worker.scan_with(
                    &plan,
                    &|id| mask.contains(id),
                    &suppresses,
                    directives.with_names(cops, self::statement_end),
                    file.correcting,
                )
            }
        };
        Ok(Inspected {
            report,
            failure,
            directives,
            mask,
        })
    }

    /// Lints the targets as `lint` does, and goes on after one that fails. A file that we
    /// panic on is left to RuboCop.
    pub(crate) fn inspect_all(
        &self,
        targets: &[Target],
        request: &Request,
        each: &mut dyn FnMut(usize, Result<FileReport, String>) -> ControlFlow<()>,
    ) {
        let plans = Plans::new();
        in_parallel(
            targets,
            self.threads,
            |worker, target| self.file(worker, &plans, target, request),
            |index, report| {
                let given_up = |panic| Ok(FileReport::panicked(&panic));
                each(index, report.unwrap_or_else(given_up))
            },
        );
    }

    fn file(
        &self,
        worker: &mut Worker,
        plans: &Plans<usize>,
        target: &Target,
        request: &Request,
    ) -> Result<FileReport, String> {
        let path = &target.path;
        let bytes = match (&target.text, &request.stdin) {
            (Some(text), _) => text.as_bytes().into(),
            (None, Some(source)) => source.clone(),
            (None, None) => std::fs::read(path).map_err(|error| match error.kind() {
                std::io::ErrorKind::NotFound => format!("No such file or directory: {path}"),
                _ => format!("{path}: {error}"),
            })?,
        };
        match request.correcting {
            Some(_) => self.correct(worker, plans, target, request, bytes),
            None => Ok(self.version(worker, plans, target, request, bytes)?.report),
        }
    }

    /// Lints and corrects until nothing changes. Directives that are then redundant go too,
    /// if nobody else has a say, and all starts again.
    fn correct(
        &self,
        worker: &mut Worker,
        plans: &Plans<usize>,
        target: &Target,
        request: &Request,
        original: Vec<u8>,
    ) -> Result<FileReport, String> {
        let may_lack_cops = target.cops.config.may_have_unknown_cops();
        let mut versions: Vec<Arc<str>> = Vec::new();
        let mut corrected = Vec::new();
        let why = loop {
            let from = versions.len();
            let bytes = versions
                .last()
                .map_or(&original[..], |text| text.as_bytes());
            let bytes = bytes.to_vec();
            let rounds = self.rounds(worker, plans, target, request, bytes, &mut versions)?;
            let mut report = match rounds {
                Ok(report) => report,
                Err(why) => break why,
            };
            if from > 0 && report.unsupported.is_some() {
                break CORRECTED_IS_BROKEN.into();
            }
            corrected.append(&mut report.offenses);
            report.offenses = std::mem::take(&mut corrected);
            if let Some(correcting) = request.correcting.filter(|_| request.is_alone) {
                report.judge_directives(&|cop| self.has(cop), may_lack_cops);
                if report.handed_over.is_empty()
                    && let Some(text) = report.remove_directives(correcting)
                {
                    let is_known = |known: &[u8]| known == text.as_bytes();
                    if is_known(&original) || versions.iter().any(|it| is_known(it.as_bytes())) {
                        break CIRCLES.into();
                    }
                    corrected = report.offenses;
                    versions.push(text);
                    continue;
                }
            }
            if let Some(last) = versions.last() {
                report.rewrite = Some(Rewrite {
                    original,
                    new: last.as_bytes().into(),
                    versions,
                });
            }
            return Ok(report);
        };
        let as_it_was = Request {
            correcting: None,
            ..request.clone()
        };
        let version = self.version(worker, plans, target, &as_it_was, original)?;
        Ok(FileReport {
            left: Some(why),
            ..version.report
        })
    }

    /// RuboCop's `do_inspection_loop`: what is left and what was corrected, or why that is
    /// RuboCop's to do. Adds what each round made of the text to `versions`.
    fn rounds(
        &self,
        worker: &mut Worker,
        plans: &Plans<usize>,
        target: &Target,
        request: &Request,
        original: Vec<u8>,
        versions: &mut Vec<Arc<str>>,
    ) -> Result<Result<FileReport, String>, String> {
        let before = versions.len();
        let mut corrected = Vec::new();
        let mut version = self.version(worker, plans, target, request, original.clone())?;
        loop {
            if let Some(why) = version.why_left() {
                return Ok(Err(why));
            }
            let Round::Corrected(text) = version.round else {
                let mut report = version.report;
                let is_broken = report.has_syntax_error() || report.unsupported.is_some();
                if versions.len() > before && is_broken {
                    return Ok(Err(CORRECTED_IS_BROKEN.into()));
                }
                corrected.append(&mut report.offenses);
                report.offenses = corrected;
                return Ok(Ok(report));
            };
            let is_known = |known: &[u8]| known == text.as_bytes();
            let mut known = versions[before..].iter();
            if is_known(&original) || known.any(|known| is_known(known.as_bytes())) {
                return Ok(Err(CIRCLES.into()));
            }
            if versions.len() - before == MOST_ROUNDS {
                return Ok(Err("the corrections don't come to an end".into()));
            }
            let offenses = version.report.offenses.into_iter();
            corrected.extend(offenses.filter(|offense| offense.corrected.is_some()));
            let bytes = text.as_bytes().into();
            versions.push(text.into());
            version = self.version(worker, plans, target, request, bytes)?;
        }
    }

    /// Lints a version of a file.
    fn version(
        &self,
        worker: &mut Worker,
        plans: &Plans<usize>,
        target: &Target,
        request: &Request,
        bytes: Vec<u8>,
    ) -> Result<Version, String> {
        let path = &target.path;
        let cops = &target.cops;
        let file = File {
            path,
            cops,
            bytes,
            ignore_directives: request.ignore_directives,
            correcting: request.correcting,
        };
        let Inspected {
            mut report,
            failure,
            directives,
            mask,
        } = self.inspect(worker, plans, file)?;
        match failure {
            Some(Failure::Unsupported(reason)) => {
                let report = FileReport {
                    unsupported: Some(reason),
                    ..FileReport::default()
                };
                return Ok(report.into());
            }
            Some(Failure::Unreadable(_)) => {
                return Ok(finish(path, "", report, &directives, request).into());
            }
            Some(Failure::Syntax(_)) | None => {}
        }
        let source = worker.ast().source();
        let round = std::mem::take(&mut report.round);
        let changes_bytes = source.has_crlf() || source.is_binary();
        let obstacle = if changes_bytes {
            Some("their line endings or encoding would change")
        } else if directives
            .opted_in()
            .iter()
            .any(|cop| !cops.is_enabled(cop))
        {
            // RuboCop runs those after all others.
            Some("a directive switches cops on")
        } else {
            None
        };
        let mut out = finish(path, source.text(), report, &directives, request);
        if request.stdin.is_some() {
            // The file by that name isn't what is linted.
            out.offenses
                .retain(|offense| *offense.cop != *SCRIPT_PERMISSION);
            out.handed_over
                .retain(|left| *left.cop != *SCRIPT_PERMISSION);
        }
        let registry = cops.config.registry();
        let runs = |cop: &str| registry.index(cop).is_some_and(|id| mask.contains(id));
        let is_new = |cop: &&String| {
            let id = registry.index(cop);
            !self.has(cop) && id.is_some_and(|id| mask.contains(id) && !cops.runs_on(id, path))
        };
        out.switched_on = directives
            .opted_in()
            .iter()
            .filter(is_new)
            .cloned()
            .collect();
        if request.check_directives
            && !directives.is_empty()
            && runs(REDUNDANT_DISABLE)
            && let Ok(source) = Source::new(path, source.raw().to_vec())
        {
            // Cops that are left out here may still find something.
            let (cops, mask) = match cops.whole() {
                Some(whole) => (whole, whole.for_file(path, directives.opted_in())),
                None => (cops, mask),
            };
            out.unjudged = Some(Box::new(Unjudged {
                source,
                directives,
                cops: cops.clone(),
                mask,
                except: request.except.clone(),
                ignore_directives: request.ignore_directives,
                correcting: request.correcting.filter(|_| !changes_bytes),
            }));
        }
        Ok(Version {
            report: out,
            round,
            obstacle,
        })
    }
}

const CIRCLES: &str = "the corrections go round in circles";
const CORRECTED_IS_BROKEN: &str = "the corrected code doesn't parse";
/// RuboCop's `MAX_ITERATIONS`.
const MOST_ROUNDS: usize = 200;

/// What one round made of a file.
struct Version {
    report: FileReport,
    round: Round,
    /// Why we can't make corrections in this text.
    obstacle: Option<&'static str>,
}

impl From<FileReport> for Version {
    fn from(report: FileReport) -> Self {
        Self {
            report,
            round: Round::Unchanged,
            obstacle: None,
        }
    }
}

impl Version {
    /// Why RuboCop has to correct the file, as far as this round shows. What it has to
    /// do in a lint run too is in the report.
    fn why_left(&self) -> Option<String> {
        let report = &self.report;
        if let Round::Conflict(cop) = &self.round {
            return Some(format!("corrections of {cop} conflict"));
        }
        if report.errors.is_empty() && self.round == Round::Unchanged {
            return None;
        }
        if !report.errors.is_empty() {
            return Some("a cop of RustyCop failed".into());
        }
        if let Some(left) = report.handed_over.first() {
            return Some(format!(
                "{} left them to RuboCop: {}",
                left.cop, left.reason
            ));
        }
        self.obstacle.map(str::to_string)
    }
}

impl Unjudged {
    fn judge(&self, out: &mut FileReport, ran: &dyn Fn(&str) -> bool, may_have_unknown_cops: bool) {
        let Self {
            source,
            directives,
            cops,
            ..
        } = self;
        let registry = cops.config.registry();
        let (corrected, left): (Vec<&Offense>, Vec<&Offense>) =
            out.offenses.iter().partition(|o| o.corrected.is_some());
        // Those that the report will drop don't count.
        let mut seen: BTreeSet<_> = corrected.iter().map(|o| o.identity()).collect();
        let found: Vec<Found<'_>> = left
            .iter()
            .filter(|offense| seen.insert(offense.identity()))
            .map(|offense| Found {
                cop: &offense.cop,
                first_line: offense.at.start_line,
                last_line: offense.at.last_line,
            })
            .collect();
        let is_settled = |cop: &str| {
            let id = registry.index(cop);
            id.is_some_and(|id| !self.mask.contains(id) || (ran(cop) && !out.crashed(cop)))
        };
        let judge = Judge {
            text: source.text(),
            cops,
            except: &self.except,
            is_settled: &is_settled,
            may_have_unknown_cops,
        };
        let redundant = redundant(directives, &found, &judge);
        if redundant.is_empty() {
            return;
        }
        let options = cops.config.options(REDUNDANT_DISABLE);
        let is = |key: &str, value: bool| options.get(key) == Some(&Value::Bool(value));
        let corrects = !is("AutoCorrect", false);
        let severity = cops.config.severity(REDUNDANT_DISABLE);
        let safe = !is("Safe", false) && !is("SafeAutoCorrect", false);
        let cop: Arc<str> = REDUNDANT_DISABLE.into();
        let new_fixer = || Fixer::new(source.text().len() as u32);
        let applies = |mode: &Correcting| safe || *mode == Correcting::All;
        let mut fixes = self.correcting.filter(applies).map(|_| new_fixer());
        for found in redundant {
            let at = location(source, found.at);
            let fix = found.fix.filter(|_| corrects);
            let suppressed = suppression(&cop, at, directives, self.ignore_directives);
            if let (Some((span, text)), None) = (fix, &suppressed) {
                let mut one = new_fixer();
                one.replace(span, text);
                fixes = fixes.and_then(|mut all| all.absorb(one).is_ok().then_some(all));
            }
            out.offenses.push(Offense {
                cop: cop.clone(),
                message: found.message,
                severity: severity.unwrap_or(Severity::Warning),
                suppressed,
                at,
                correctable: fix.is_some(),
                corrected: None,
                correction: fix.map(|(span, text)| Correction {
                    safe,
                    edits: vec![Edit {
                        at: location(source, span),
                        replacement: text.into(),
                    }],
                }),
            });
        }
        out.cleaned = fixes
            .filter(|fixes| !fixes.is_empty())
            .map(|fixes| fixes.apply(source.text()).into());
        if out.text.is_empty() {
            out.text = source.text().into();
        }
    }
}

impl Linter for Native {
    fn has(&self, cop: &str) -> bool {
        cop == SYNTAX || cop == REDUNDANT_DISABLE || self.cops.contains_key(cop)
    }

    fn plugins(&self) -> Arc<[PluginConfig]> {
        self.plugins.clone()
    }

    fn lint(
        &self,
        targets: &[Target],
        request: &Request,
        each: &mut dyn FnMut(usize, FileReport) -> ControlFlow<()>,
    ) -> Result<(), String> {
        let mut result = Ok(());
        self.inspect_all(targets, request, &mut |index, report| match report {
            Ok(report) => each(index, report),
            Err(message) => {
                result = Err(message);
                ControlFlow::Break(())
            }
        });
        result
    }
}

/// From the engine's report to ours, with the directives' reasons.
fn finish(
    path: &str,
    text: &str,
    report: Report,
    directives: &Directives,
    request: &Request,
) -> FileReport {
    let text = if report.offenses.is_empty() { "" } else { text };
    let line = |number: u32| {
        text.split('\n')
            .nth(number as usize - 1)
            .unwrap_or_default()
    };
    let offense = |found: crate::engine::Reported| Offense {
        suppressed: found.suppressed.then(|| {
            suppression(&found.cop, found.at, directives, request.ignore_directives).flatten()
        }),
        cop: found.cop,
        message: found.message.into_owned(),
        severity: found.severity,
        at: found.at,
        correctable: found.correctable,
        corrected: found.corrected.then(|| line(found.at.start_line).into()),
        correction: found.correction,
    };
    let mut allowed = report.allowed;
    for left in &report.handed_over {
        let mut unknown = Allowed::default();
        unknown.unknown();
        allowed.push((left.cop.clone(), unknown));
    }
    FileReport {
        allowed,
        handed_over: report.handed_over,
        offenses: report.offenses.into_iter().map(offense).collect(),
        text: text.into(),
        errors: report.errors.iter().map(|e| cop_error(path, e)).collect(),
        warnings: directives.warnings().to_vec(),
        ..FileReport::default()
    }
}

fn suppression(
    cop: &str,
    at: Location,
    directives: &Directives,
    ignore_directives: bool,
) -> Option<Option<String>> {
    let (first, last) = (at.start_line, at.last_line);
    if ignore_directives || !directives.suppresses(cop, first, last) {
        return None;
    }
    let reason = directives.justification(cop, first, last);
    Some(reason.map(str::to_string))
}

fn cop_error(path: &str, error: &CopError) -> String {
    let at = error.at.map_or(String::new(), |at| {
        format!(":{}:{}", at.start_line, at.start_column - 1)
    });
    format!(
        "An error occurred while {} cop was inspecting {path}{at}.\n{} ({})",
        error.cop, error.message, error.thrown_at
    )
}

pub(crate) fn location(source: &Source, at: Span) -> Location {
    Location {
        start_line: source.line(at.start),
        start_column: source.column(at.start) + 1,
        last_line: source.line(at.end),
        last_column: source.column(at.end).max(1),
        begin_pos: source.char_offset(at.start),
        end_pos: source.char_offset(at.end),
    }
}

/// The last line of the statement that starts on `line`, its heredocs included.
fn statement_end(ast: &Ast, line: u32) -> Option<u32> {
    let mut statement = None;
    for node in ast.root()?.each_node() {
        if node.has_span() && node.kind() != Kind::Begin && node.first_line() == line {
            let last = node.last_line();
            if statement.is_none_or(|(_, longest)| last > longest) {
                statement = Some((node, last));
            }
        }
    }
    let ends = statement?.0.each_node().filter(|node| node.has_span());
    ends.map(|node| match node.loc(Part::HeredocEnd) {
        Some(end) => ast.source().line(end.start),
        None => node.last_line(),
    })
    .max()
}
