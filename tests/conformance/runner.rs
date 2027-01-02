//! Replays fixtures and decides, per cop, whether we match RuboCop.

use crate::fixture::{Case, CopCases, Offense};
use rustycop::testing::Allowed;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// What the engine must provide to be tested: run `case.cop`, and only that
/// cop, over `case.source`, and say what `rubocop -f json` would.
pub(crate) trait Linter: Sync {
    fn lint(&self, case: &Case) -> Outcome;
}

impl<F: Fn(&Case) -> Outcome + Sync> Linter for F {
    fn lint(&self, case: &Case) -> Outcome {
        self(case)
    }
}

pub(crate) enum Outcome {
    /// We have no such cop. The same answer for all of a cop's cases.
    NotPorted,
    /// The offenses in any order, suppressed ones only if the case records them,
    /// and the settings that would have allowed them.
    Found(Vec<Offense>, Allowed),
    /// The cop, the parser or the config failed.
    Error(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Status {
    Passed,
    /// Something differs and is not a listed difference.
    Failed,
    /// Nothing differs, but no example expects an offense: proves little.
    Unexercised,
    NotPorted,
}

#[derive(Debug)]
pub(crate) struct CopReport {
    pub(crate) cop: String,
    pub(crate) status: Status,
    pub(crate) cases: usize,
    pub(crate) known: usize,
    /// What to print for each case that differs.
    pub(crate) failures: Vec<String>,
}

/// Differences we accept: case id to reason, by cop. `*` stands for the cop as
/// a whole, where no fixture can exercise it.
#[derive(Debug, Default)]
pub(crate) struct Known(BTreeMap<(String, String), String>);

impl Known {
    /// Lines of `cop <tab> case <tab> reason`; `#` starts a comment.
    pub(crate) fn parse(text: &str) -> Result<Self, String> {
        let mut known = Self::default();
        for (number, line) in text.lines().enumerate() {
            if line.trim().is_empty() || line.starts_with('#') {
                continue;
            }
            let at = number + 1;
            let fields: Vec<&str> = line.split('\t').map(str::trim).collect();
            let [cop, case, reason] = fields[..] else {
                return Err(format!(
                    "line {at}: want cop, case and reason, tab-separated"
                ));
            };
            if reason.is_empty() {
                return Err(format!("line {at}: {cop} {case} has no reason"));
            }
            let key = (cop.to_string(), case.to_string());
            if known.0.insert(key, reason.into()).is_some() {
                return Err(format!("line {at}: {cop} {case} is listed twice"));
            }
        }
        Ok(known)
    }

    fn of(&self, cop: &str) -> BTreeSet<&str> {
        let entries = self.0.keys().filter(|(name, _)| name == cop);
        entries.map(|(_, case)| case.as_str()).collect()
    }
}

/// One report per cop, in order. `sources` are the cops with a file under
/// `src/cops`, as `cop_sources` finds them.
pub(crate) fn run(
    linter: &dyn Linter,
    cops: &[CopCases],
    known: &Known,
    sources: &BTreeSet<String>,
) -> Vec<CopReport> {
    let next = AtomicUsize::new(0);
    let reports = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..std::thread::available_parallelism().map_or(1, |n| n.get()) {
            scope.spawn(|| {
                while let Some(cop) = cops.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let has_source = sources.contains(&source_key(&cop.cop));
                    let report = run_cop(linter, cop, &known.of(&cop.cop), has_source);
                    reports.lock().unwrap().push(report);
                }
            });
        }
    });
    let mut reports = reports.into_inner().unwrap();
    reports.sort_by(|a: &CopReport, b| a.cop.cmp(&b.cop));
    reports
}

/// What to print, with the first `shown` failures of each cop, and whether all
/// is well. A cop named in `wanted` must be ported.
pub(crate) fn summary(reports: &[CopReport], wanted: &[String], shown: usize) -> (String, bool) {
    let mut text = String::new();
    let mut ok = true;
    for report in reports {
        ok &= report.failures.is_empty();
        let label = match report.status {
            Status::Passed => "passed",
            Status::Failed => "FAILED",
            Status::Unexercised => "unexercised",
            Status::NotPorted if wanted.contains(&report.cop) => {
                ok = false;
                "not ported"
            }
            Status::NotPorted => continue,
        };
        let known = match report.known {
            0 => String::new(),
            n => format!(", {n} known differences"),
        };
        let cases = report.cases;
        writeln!(text, "{label:<12} {} ({cases} cases{known})", report.cop).unwrap();
        for failure in report.failures.iter().take(shown) {
            writeln!(text, "{failure}").unwrap();
        }
        if report.failures.len() > shown {
            writeln!(text, "  and {} more\n", report.failures.len() - shown).unwrap();
        }
    }
    let count = |status| reports.iter().filter(|r| r.status == status).count();
    writeln!(
        text,
        "conformance: {} passed, {} failed, {} unexercised, {} not ported",
        count(Status::Passed),
        count(Status::Failed),
        count(Status::Unexercised),
        count(Status::NotPorted)
    )
    .unwrap();
    (text, ok)
}

/// Entries for cops that have no fixtures at all: misspelt, or since removed.
pub(crate) fn unknown_cops(cops: &[CopCases], known: &Known) -> Vec<String> {
    let names: BTreeSet<&str> = cops.iter().map(|c| c.cop.as_str()).collect();
    let listed: BTreeSet<&str> = known.0.keys().map(|(cop, _)| cop.as_str()).collect();
    listed.difference(&names).map(|c| c.to_string()).collect()
}

/// Cops with a file and no fixtures, as `cop_sources` names them: nothing else would mention them.
pub(crate) fn without_fixtures(cops: &[CopCases], sources: &BTreeSet<String>) -> Vec<String> {
    let recorded: BTreeSet<String> = cops.iter().map(|c| source_key(&c.cop)).collect();
    sources.difference(&recorded).cloned().collect()
}

fn run_cop(
    linter: &dyn Linter,
    cop: &CopCases,
    known: &BTreeSet<&str>,
    has_source: bool,
) -> CopReport {
    let mut failures = Vec::new();
    let mut differing = BTreeSet::new();
    let mut not_ported = 0;
    for case in &cop.cases {
        let outcome = catch_unwind(AssertUnwindSafe(|| linter.lint(case)))
            .unwrap_or_else(|panic| Outcome::Error(format!("panicked: {}", panic_text(&*panic))));
        let difference = match outcome {
            Outcome::NotPorted => {
                not_ported += 1;
                continue;
            }
            Outcome::Error(error) => Some(format!("  error: {error}\n")),
            Outcome::Found(actual, allowed) => {
                let offenses = difference(&case.expected, &actual);
                let allowed = (allowed != case.allowed).then(|| {
                    let (rubocop, rustycop) = (case.allowed.lines(), allowed.lines());
                    format!("  for a todo file:\n  rubocop  {rubocop:?}\n  rustycop {rustycop:?}\n")
                });
                match (offenses, allowed) {
                    (Some(offenses), Some(allowed)) => Some(offenses + &allowed),
                    (offenses, allowed) => offenses.or(allowed),
                }
            }
        };
        if let Some(difference) = difference {
            differing.insert(case.id.as_str());
            if !known.contains(case.id.as_str()) {
                failures.push(describe(case, &difference));
            }
        }
    }

    let all = cop.cases.len();
    let ported = not_ported < all;
    if ported && not_ported > 0 {
        failures.push(format!(
            "the cop is ported for some cases and not for {not_ported} others\n"
        ));
    }
    if !ported && has_source {
        failures.push("there is a file for it under src/cops, but it is not registered\n".into());
    }
    let exercised = cop.cases.iter().any(|case| !case.expected.is_empty());
    let accepted_unexercised = known.contains("*");
    for entry in known {
        let stale = match *entry {
            _ if !ported => Some("the cop is not ported"),
            "*" if exercised => Some("fixtures exercise this cop"),
            "*" => None,
            id if !cop.cases.iter().any(|case| case.id == id) => Some("there is no such case"),
            id if !differing.contains(id) => Some("we match RuboCop"),
            _ => None,
        };
        if let Some(why) = stale {
            failures.push(format!(
                "stale known difference {entry}: {why}; remove it\n"
            ));
        }
    }
    if ported && !exercised && !accepted_unexercised {
        failures.push(
            "no fixture expects an offense, so passing proves nothing: test the cop another way, \
             and list it as `*` in known-differences.tsv with where\n"
                .into(),
        );
    }

    let status = match () {
        () if !ported && failures.is_empty() => Status::NotPorted,
        () if ported && !exercised && differing.is_empty() => Status::Unexercised,
        () if !failures.is_empty() => Status::Failed,
        () => Status::Passed,
    };
    CopReport {
        cop: cop.cop.clone(),
        status,
        cases: all,
        known: differing.len() - differing.iter().filter(|id| !known.contains(*id)).count(),
        failures,
    }
}

/// Offenses on one side only, counting repeats. `None` when both agree.
fn difference(expected: &[Offense], actual: &[Offense]) -> Option<String> {
    let mut missing = expected.to_vec();
    let mut extra = Vec::new();
    for offense in actual {
        match missing.iter().position(|o| o == offense) {
            Some(at) => drop(missing.swap_remove(at)),
            None => extra.push(offense),
        }
    }
    if missing.is_empty() && extra.is_empty() {
        return None;
    }
    let mut text = String::new();
    for (side, offenses) in [("rubocop ", missing.iter().collect()), ("rustycop", extra)] {
        for offense in offenses {
            writeln!(text, "  {side} {}", show(offense)).unwrap();
        }
    }
    Some(text)
}

fn show(o: &Offense) -> String {
    let mut text = format!(
        "{}:{}-{}:{} ({} chars) {}: {:?} correctable={}",
        o.start_line,
        o.start_column,
        o.last_line,
        o.last_column,
        o.length,
        o.severity,
        o.message,
        o.correctable
    );
    if o.suppressed {
        text.push_str(" suppressed");
    }
    if let Some(correction) = &o.correction {
        write!(text, " safe={} edits:", correction.safe).unwrap();
        for edit in &correction.edits {
            let (begin, end) = (edit.begin_pos, edit.end_pos);
            write!(text, " {begin}..{end}={:?}", edit.replacement).unwrap();
        }
    }
    text
}

fn describe(case: &Case, difference: &str) -> String {
    let mut text = format!("{} (ruby {}.{}", case.id, case.ruby.0, case.ruby.1);
    if let Some(file) = &case.file {
        write!(text, ", file {file}").unwrap();
    }
    writeln!(text, ")").unwrap();
    writeln!(text, "  config: {:?}", case.config).unwrap();
    for (number, line) in String::from_utf8_lossy(&case.source)
        .split('\n')
        .enumerate()
    {
        writeln!(text, "  {:>3} | {}", number + 1, line.escape_debug()).unwrap();
    }
    text + difference
}

fn panic_text(panic: &dyn std::any::Any) -> String {
    let text = panic.downcast_ref::<String>().cloned();
    text.or_else(|| panic.downcast_ref::<&str>().map(|s| s.to_string()))
        .unwrap_or_default()
}

/// Keys of the cops that have a file, `src/cops/<department>/<name>.rs`.
pub(crate) fn cop_sources(dir: &Path) -> BTreeSet<String> {
    let entries = |dir: &Path| {
        let entries = std::fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
        entries.map(|e| e.unwrap().path()).collect::<Vec<_>>()
    };
    let departments = entries(dir).into_iter().filter(|d| d.is_dir());
    departments
        .filter(|d| !d.ends_with("support"))
        .flat_map(|d| entries(&d))
        .filter(|file| !file.ends_with("mod.rs"))
        .map(|file| {
            let file = file.strip_prefix(dir).unwrap().with_extension("");
            source_key(&file.to_string_lossy())
        })
        .collect()
}

/// The same for `Style/NestedTernaryOperator` and `style/nested_ternary_operator`.
fn source_key(name: &str) -> String {
    name.replace('_', "").to_lowercase()
}
