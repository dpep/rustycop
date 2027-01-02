//! Runs RuboCop's part here where that is known to work: cops whose Ruby code
//! we can read, once they have given the same results as RuboCop on all of the
//! project.
//!
//! Even then only "nothing to report" is taken from them. Whatever one finds
//! goes to RuboCop, which has the last word.

use super::cache::Cache;
use super::wire::{self, Block};
use crate::cli::lint::{FileReport, Linter, Native, Offense, Request, Target};
use crate::config::CopSet;
use crate::engine::{ActiveCop, Edit};
use crate::rubycop::{Found, Loaded, Needed, read_loaded};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ops::ControlFlow;
use std::sync::Arc;
use std::thread::JoinHandle;

/// What a full run has shown of a cop.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Verdict {
    /// The same results as RuboCop's, on so many files and with so many offenses.
    Same { files: usize, offenses: usize },
    /// Other results, and where.
    Differs(String),
    /// Why its code can't be run here.
    Refused(String),
}

/// By cop, for one config and the code that was loaded.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Verdicts {
    pub(super) by_cop: BTreeMap<String, Verdict>,
    /// Of cops that depend on more than a file, the checksum that the verdict is for.
    pub(super) checksums: BTreeMap<String, String>,
}

impl Verdicts {
    /// Whether the cop may run here.
    pub(super) fn allows(&self, cop: &str) -> bool {
        matches!(self.by_cop.get(cop), Some(Verdict::Same { files: 1.., .. }))
    }

    /// Drops what was found with other checksums than these.
    pub(super) fn retain_fresh(&mut self, checksums: &BTreeMap<String, String>) {
        let known = &self.checksums;
        self.by_cop
            .retain(|cop, _| known.get(cop) == checksums.get(cop));
        let kept = &self.by_cop;
        self.checksums.retain(|cop, _| kept.contains_key(cop));
    }

    /// Why RuboCop has to be asked about a cop that found nothing it could confirm.
    pub(super) fn obstacle(&self, cop: &str) -> String {
        match self.by_cop.get(cop) {
            None => "no full run has compared it yet".into(),
            Some(Verdict::Same { files: 0, .. }) => "the last full run had no file for it".into(),
            Some(Verdict::Same { .. }) => "it runs here".into(),
            Some(Verdict::Differs(at)) => format!("rustycop had another result at {at}"),
            Some(Verdict::Refused(why)) => why.clone(),
        }
    }

    /// Who runs the cop, for a reader.
    pub(crate) fn describe(&self, cop: &str) -> Option<String> {
        let count = |n: usize, what: &str| match n {
            1 => format!("1 {what}"),
            n => format!("{n} {what}s"),
        };
        Some(match self.by_cop.get(cop)? {
            Verdict::Same { files: 0, .. } => {
                "RuboCop, as the last full run had no file to compare rustycop's results on".into()
            }
            Verdict::Same { files, offenses } => {
                let found = match offenses {
                    0 => "but it found nothing there".into(),
                    n => format!("with {}", count(*n, "offense")),
                };
                format!(
                    "rustycop, interpreted from its Ruby code, and RuboCop confirms what it finds; \
                     in the last full run the two agreed on {}, {found}",
                    count(*files, "file")
                )
            }
            Verdict::Differs(at) => {
                format!("RuboCop, as rustycop had another result with its Ruby code at {at}")
            }
            Verdict::Refused(why) => {
                format!("RuboCop, as rustycop can't interpret its Ruby code: {why}")
            }
        })
    }

    pub(super) fn write(&self) -> String {
        let mut out = String::new();
        for (cop, verdict) in &self.by_cop {
            match verdict {
                Verdict::Same { files, offenses } => {
                    let (files, offenses) = (files.to_string(), offenses.to_string());
                    wire::line(&mut out, ["same", cop, &files, &offenses]);
                }
                Verdict::Differs(at) => wire::line(&mut out, ["differs", cop, at]),
                Verdict::Refused(why) => wire::line(&mut out, ["refused", cop, why]),
            }
        }
        for (cop, checksum) in &self.checksums {
            wire::line(&mut out, ["checksum", cop, checksum]);
        }
        out
    }

    pub(super) fn read(text: &str) -> Option<Self> {
        let mut verdicts = Self::default();
        for line in text.lines() {
            let fields = wire::fields(line);
            let fields: Vec<&str> = fields.iter().map(String::as_str).collect();
            let (cop, verdict) = match fields[..] {
                ["checksum", cop, checksum] => {
                    verdicts.checksums.insert(cop.into(), checksum.into());
                    continue;
                }
                ["same", cop, files, offenses] => {
                    let (files, offenses) = (files.parse().ok()?, offenses.parse().ok()?);
                    (cop, Verdict::Same { files, offenses })
                }
                ["differs", cop, at] => (cop, Verdict::Differs(at.into())),
                ["refused", cop, why] => (cop, Verdict::Refused(why.into())),
                _ => return None,
            };
            verdicts.by_cop.insert(cop.into(), verdict);
        }
        Some(verdicts)
    }
}

/// Cops read from the code that the project's RuboCop has loaded.
pub(super) struct Interpreter {
    native: Native,
    refused: BTreeMap<String, String>,
}

impl Interpreter {
    /// Reads `cops`, for these configs. What goes wrong with one of them keeps
    /// that one out.
    fn new(loaded: &Loaded, cops: &BTreeSet<String>, configs: &[Arc<CopSet>]) -> Self {
        let names: Vec<&str> = cops.iter().map(String::as_str).collect();
        let read = read_loaded(loaded, &names, None);
        Self::of(read.map(|(found, _)| found), cops, configs)
    }

    /// The same for cops that may run here. What they need of the code is kept under
    /// `key`, so that only the first run has to read all of it.
    pub(super) fn of_allowed(
        loaded: &Loaded,
        cops: &BTreeSet<String>,
        cache: &Cache,
        key: &str,
    ) -> Self {
        let names: Vec<&str> = cops.iter().map(String::as_str).collect();
        let known = cache.get(key).and_then(|text| read_needed(&text));
        if let Some(known) = &known
            && known.cops.is_superset(cops)
            && let Ok((found, _)) = read_loaded(loaded, &names, Some(known))
        {
            return Self::of(Ok(found), cops, &[]);
        }
        // Other files will have other cops, and those need not read it all again.
        let known = known.unwrap_or_default();
        let all: Vec<&str> = known.cops.union(cops).map(String::as_str).collect();
        let read = read_loaded(loaded, &all, None).map(|(mut found, needed)| {
            if let Some(needed) = needed {
                cache.put(key, &write_needed(&needed));
            }
            found.retain(|found| cops.contains(&found.name));
            found
        });
        Self::of(read, cops, &[])
    }

    fn of(
        read: Result<Vec<Found>, String>,
        cops: &BTreeSet<String>,
        configs: &[Arc<CopSet>],
    ) -> Self {
        let mut refused = BTreeMap::new();
        let mut defs = Vec::new();
        match read {
            Err(error) => refused.extend(cops.iter().map(|cop| (cop.clone(), error.clone()))),
            Ok(all) => {
                for found in all {
                    let def = match found.cop {
                        Ok(cop) => cop.def(),
                        Err(reasons) => {
                            let why = reasons.first().map(ToString::to_string);
                            refused.insert(found.name, why.unwrap_or_default());
                            continue;
                        }
                    };
                    let rejects = configs.iter().find_map(|set| {
                        let id = set.config.registry().index(&def.name)?;
                        ActiveCop::new(id, &def, &set.config.cop(&def.name)).err()
                    });
                    match rejects {
                        Some(error) => {
                            refused.insert(found.name, error.to_string());
                        }
                        None => defs.push(def),
                    }
                }
            }
        }
        Self {
            native: Native::new(defs),
            refused,
        }
    }

    /// What the cops say of each target. `None` for a file that can't be read
    /// or parsed here.
    pub(super) fn inspect(&self, targets: &[Target], request: &Request) -> Vec<Option<Findings>> {
        let request = Request {
            check_directives: false,
            correcting: None,
            ..request.clone()
        };
        let mut all = Vec::with_capacity(targets.len());
        let each = &mut |_, report: Result<FileReport, String>| {
            all.push(report.ok().and_then(Findings::new));
            ControlFlow::Continue(())
        };
        self.native.inspect_all(targets, &request, each);
        all
    }

    pub(super) fn has(&self, cop: &str) -> bool {
        self.native.has(cop)
    }
}

pub(super) fn write_needed(needed: &Needed) -> String {
    let mut out = String::new();
    let cops: Vec<String> = needed.cops.iter().cloned().collect();
    let lists = [&cops, &needed.files, &needed.defined, &needed.set_by_config];
    for list in lists {
        wire::line(&mut out, list.iter().map(String::as_str));
    }
    out
}

pub(super) fn read_needed(text: &str) -> Option<Needed> {
    let list = |line: &str| match line {
        "" => Vec::new(),
        _ => wire::fields(line),
    };
    let lists: Vec<Vec<String>> = text.lines().map(list).collect();
    let [cops, files, defined, set_by_config] = lists.try_into().ok()?;
    Some(Needed {
        cops: cops.into_iter().collect(),
        files,
        defined,
        set_by_config,
    })
}

/// What the cops found in a file.
#[derive(Debug)]
pub(super) struct Findings {
    report: FileReport,
}

/// One cop's part of `Findings`, or of a block.
#[derive(Debug, PartialEq)]
struct Results<'r> {
    offenses: Vec<Comparable<'r>>,
    allowed: Vec<Vec<Vec<String>>>,
}

/// All of an offense that matters to a user.
type Comparable<'r> = ([u32; 6], &'r str, &'static str, [bool; 3], Vec<&'r Edit>);

impl Findings {
    fn new(report: FileReport) -> Option<Self> {
        let is_read = report.unsupported.is_none() && !report.has_syntax_error();
        is_read.then_some(Self { report })
    }

    /// Whether the cop got to the end of the file.
    pub(super) fn is_settled(&self, cop: &str) -> bool {
        !self.report.handed_over.iter().any(|left| *left.cop == *cop) && !self.report.crashed(cop)
    }

    /// Why RuboCop has to be asked about a cop that ran here.
    pub(super) fn open_question(&self, cop: &str) -> String {
        let mut left = self.report.handed_over.iter();
        match left.find(|left| *left.cop == *cop) {
            Some(left) => left.reason.clone(),
            None if self.report.crashed(cop) => "it failed in rustycop".into(),
            None => "to confirm what rustycop found".into(),
        }
    }

    /// What these cops found, for when RuboCop isn't there to confirm it.
    pub(super) fn unconfirmed(&self, cops: &[String]) -> Block {
        let is_one = |cop: &str| cops.iter().any(|name| name == cop) && self.is_settled(cop);
        let offenses = self.report.offenses.iter();
        let allowed = self.report.allowed.iter();
        Block {
            offenses: offenses.filter(|o| is_one(&o.cop)).cloned().collect(),
            allowed: allowed.filter(|(cop, _)| is_one(cop)).cloned().collect(),
            ..Block::default()
        }
    }

    /// The cops of these that have nothing to report, as RuboCop would say so.
    pub(super) fn quiet(&self, cops: &[String], path: &str) -> Block {
        let quiet = cops.iter().filter(|cop| {
            self.is_settled(cop) && !self.report.offenses.iter().any(|o| *o.cop == ***cop)
        });
        let here: Vec<String> = quiet.cloned().collect();
        let allowed = self.report.allowed.iter();
        let allowed = allowed.filter(|(cop, _)| here.iter().any(|name| **name == **cop));
        Block {
            path: path.into(),
            allowed: allowed.cloned().collect(),
            here,
            ..Block::default()
        }
    }
}

fn results<'r>(
    cop: &str,
    offenses: &'r [Offense],
    allowed: &'r [(Arc<str>, crate::cop::Allowed)],
) -> Results<'r> {
    let offenses = offenses.iter().filter(|offense| *offense.cop == *cop);
    let mut offenses: Vec<Comparable<'r>> = offenses
        .map(|offense| {
            let at = offense.at;
            let edits = offense.correction.iter().flat_map(|fix| &fix.edits);
            let edits: Vec<&Edit> = edits.collect();
            let is_safe = offense.correction.as_ref().is_none_or(|fix| fix.safe);
            let position = [
                at.begin_pos,
                at.end_pos,
                at.start_line,
                at.start_column,
                at.last_line,
                at.last_column,
            ];
            let flags = [
                offense.suppressed.is_some(),
                offense.correctable,
                edits.is_empty() || is_safe,
            ];
            let severity = offense.severity.name();
            (position, &*offense.message, severity, flags, edits)
        })
        .collect();
    offenses.sort_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)));
    let allowed = allowed.iter().filter(|(of, _)| **of == *cop);
    Results {
        offenses,
        allowed: allowed.map(|(_, notes)| notes.lines()).collect(),
    }
}

/// How a cop did on a file where both sides ran it: the number of offenses, or
/// the place where they differ. `None` if one side has no answer.
fn compare(cop: &str, ours: &Findings, theirs: &Block) -> Option<Result<usize, String>> {
    if !ours.is_settled(cop) || has_failed(theirs, cop) {
        return None;
    }
    let here = results(cop, &ours.report.offenses, &ours.report.allowed);
    let there = results(cop, &theirs.offenses, &theirs.allowed);
    if here == there {
        return Some(Ok(here.offenses.len()));
    }
    let mut pairs = (0..).map(|i| (here.offenses.get(i), there.offenses.get(i)));
    let (a, b) = pairs.find(|(a, b)| a != b || a.is_none())?;
    let line = a.into_iter().chain(b).map(|offense| offense.0[2]).min();
    Some(Err(format!("{}:{}", theirs.path, line.unwrap_or(1))))
}

/// The cops of these that RuboCop has other results for.
pub(super) fn disagreements(
    cops: &[String],
    ours: &Findings,
    theirs: &Block,
) -> Vec<(String, Verdict)> {
    let differs = |cop: &String| {
        let place = compare(cop, ours, theirs)?.err()?;
        Some((cop.clone(), Verdict::Differs(place)))
    };
    cops.iter().filter_map(differs).collect()
}

/// A full run's comparison of both sides, for files that RuboCop does anyway.
pub(super) struct Check {
    /// Of each file, by its place in the run.
    places: Vec<usize>,
    work: JoinHandle<(Interpreter, Vec<Option<Findings>>)>,
    theirs: HashMap<usize, Block>,
}

impl Check {
    /// Starts on these files, while RuboCop does them too.
    pub(super) fn start(
        loaded: Loaded,
        cops: BTreeSet<String>,
        files: Vec<(usize, Target)>,
        request: &Request,
    ) -> Self {
        let (places, targets): (Vec<usize>, Vec<Target>) = files.into_iter().unzip();
        let request = request.clone();
        let work = std::thread::spawn(move || {
            let mut configs: Vec<Arc<CopSet>> = Vec::new();
            for target in &targets {
                if !configs.iter().any(|set| Arc::ptr_eq(set, &target.cops)) {
                    configs.push(target.cops.clone());
                }
            }
            let interpreter = Interpreter::new(&loaded, &cops, &configs);
            let findings = interpreter.inspect(&targets, &request);
            (interpreter, findings)
        });
        Self {
            places,
            work,
            theirs: HashMap::new(),
        }
    }

    /// Takes RuboCop's results for the file at `place`.
    pub(super) fn hear(&mut self, place: usize, block: &Block) {
        if self.places.binary_search(&place).is_ok() {
            self.theirs.insert(place, block.clone());
        }
    }

    /// The verdict on each config's `candidates`. `cops_of` has the config of a
    /// file and the cops that apply to it. `None` if our side gave up.
    pub(super) fn finish<'c>(
        self,
        candidates: &[BTreeSet<String>],
        cops_of: impl Fn(usize) -> (usize, &'c [String]),
    ) -> Option<Vec<Verdicts>> {
        let (interpreter, findings) = self.work.join().ok()?;
        let start = |cop: &String| {
            let verdict = match interpreter.refused.get(cop) {
                Some(why) => Verdict::Refused(why.clone()),
                None => Verdict::Same {
                    files: 0,
                    offenses: 0,
                },
            };
            (cop.clone(), verdict)
        };
        let all = candidates.iter();
        let all = all.map(|cops| Verdicts {
            by_cop: cops.iter().map(start).collect(),
            ..Verdicts::default()
        });
        let mut all: Vec<Verdicts> = all.collect();
        for (place, ours) in self.places.iter().zip(&findings) {
            let (Some(ours), Some(theirs)) = (ours, self.theirs.get(place)) else {
                continue;
            };
            let (config, cops) = cops_of(*place);
            for cop in cops.iter().filter(|cop| !theirs.idle.contains(cop)) {
                let verdict = all[config].by_cop.get_mut(cop);
                let Some(verdict @ Verdict::Same { .. }) = verdict else {
                    continue;
                };
                match (compare(cop, ours, theirs), &mut *verdict) {
                    (Some(Ok(found)), Verdict::Same { files, offenses }) => {
                        *files += 1;
                        *offenses += found;
                    }
                    (Some(Err(place)), _) => *verdict = Verdict::Differs(place),
                    _ => {}
                }
            }
        }
        Some(all)
    }
}

fn has_failed(block: &Block, cop: &str) -> bool {
    let start = format!("An error occurred while {cop} cop ");
    block.errors.iter().any(|error| error.starts_with(&start))
}
