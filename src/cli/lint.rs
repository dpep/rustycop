//! Between the command line and the engine: one file in, its offenses out.

use crate::config::{CopMask, CopSet, PluginConfig, Value};
use crate::cop::{Allowed, CopDef, Plugin, Severity};
use crate::directive::{Directives, Found, Judge, REDUNDANT_DISABLE, redundant};
use crate::engine::{
    ActiveCop, CopError, Correction, Edit, Failure, HandedOver, Location, Plans, Report, Worker,
    in_parallel,
};
use crate::source::{Source, Span};
use crate::tree::{Ast, Kind, Part};
use rustc_hash::FxHashMap;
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
}

pub(crate) trait Linter: Sync {
    /// Whether it has this cop.
    fn has(&self, cop: &str) -> bool;

    /// What its plugins add to config.
    fn plugins(&self) -> Arc<[PluginConfig]> {
        Arc::default()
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
    /// The source that positions refer to. Empty without offenses.
    pub(crate) text: String,
    /// Cops that failed, in words.
    pub(crate) errors: Vec<String>,
    /// For stderr: directives that name cops badly.
    pub(crate) warnings: Vec<String>,
    /// Why only RuboCop can inspect the file, if so.
    pub(crate) unsupported: Option<String>,
    /// The file's directives, if `Lint/RedundantCopDisableDirective` is on.
    pub(crate) unjudged: Option<Box<Unjudged>>,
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
        if let Some(unjudged) = self.unjudged.take() {
            unjudged.judge(self, ran, may_have_unknown_cops);
        }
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
    pub(crate) correction: Option<Correction>,
}

/// One file for `Native::inspect`.
pub(crate) struct File<'f> {
    /// Absolute, or `NO_FILE`.
    pub(crate) path: &'f str,
    pub(crate) cops: &'f Arc<CopSet>,
    pub(crate) bytes: Vec<u8>,
    pub(crate) ignore_directives: bool,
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
        for (id, def) in known {
            let name = &*def.name;
            let opted_in = opted_in.iter().any(|cop| cop == name);
            if opted_in || (cops.is_enabled(name) && def.meta.supports(ruby)) {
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
        let directives = Directives::new(text, ast.comments(), path, cops, &statement_end);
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

    /// Lints the targets as `lint` does, and goes on after one that fails.
    pub(crate) fn inspect_all(
        &self,
        targets: &[Target],
        request: &Request,
        each: &mut dyn FnMut(usize, Result<FileReport, String>) -> ControlFlow<()>,
    ) {
        let plans = Plans::new();
        let size = |target: &Target| std::fs::metadata(&target.path).map_or(0, |meta| meta.len());
        in_parallel(
            targets,
            self.threads,
            size,
            |worker, target| self.file(worker, &plans, target, request),
            each,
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
        let cops = &target.cops;
        let bytes = match &request.stdin {
            Some(source) => source.clone(),
            None => std::fs::read(path).map_err(|error| match error.kind() {
                std::io::ErrorKind::NotFound => format!("No such file or directory: {path}"),
                _ => format!("{path}: {error}"),
            })?,
        };
        let file = File {
            path,
            cops,
            bytes,
            ignore_directives: request.ignore_directives,
        };
        let Inspected {
            report,
            failure,
            directives,
            mask,
        } = self.inspect(worker, plans, file)?;
        match failure {
            Some(Failure::Unsupported(reason)) => {
                return Ok(FileReport {
                    unsupported: Some(reason),
                    ..FileReport::default()
                });
            }
            Some(Failure::Unreadable(_)) => {
                return Ok(finish(path, "", report, &directives, request));
            }
            Some(Failure::Syntax(_)) | None => {}
        }
        let source = worker.ast().source();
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
        if request.check_directives
            && !directives.is_empty()
            && runs(REDUNDANT_DISABLE)
            && let Ok(source) = Source::new(path, source.raw().to_vec())
        {
            out.unjudged = Some(Box::new(Unjudged {
                source,
                directives,
                cops: cops.clone(),
                mask,
                except: request.except.clone(),
                ignore_directives: request.ignore_directives,
            }));
        }
        Ok(out)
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
        let found: Vec<Found<'_>> = out
            .offenses
            .iter()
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
        let cop: Arc<str> = REDUNDANT_DISABLE.into();
        for found in redundant {
            let at = location(source, found.at);
            let fix = found.fix.filter(|_| corrects);
            out.offenses.push(Offense {
                cop: cop.clone(),
                message: found.message,
                severity: severity.unwrap_or(Severity::Warning),
                suppressed: suppression(&cop, at, directives, self.ignore_directives),
                at,
                correctable: fix.is_some(),
                correction: fix.map(|(span, text)| Correction {
                    safe: !is("Safe", false) && !is("SafeAutoCorrect", false),
                    edits: vec![Edit {
                        at: location(source, span),
                        replacement: text.into(),
                    }],
                }),
            });
        }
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
    let offense = |found: crate::engine::Reported| Offense {
        suppressed: found.suppressed.then(|| {
            suppression(&found.cop, found.at, directives, request.ignore_directives).flatten()
        }),
        cop: found.cop,
        message: found.message.into_owned(),
        severity: found.severity,
        at: found.at,
        correctable: found.correctable,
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
        unsupported: None,
        unjudged: None,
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
