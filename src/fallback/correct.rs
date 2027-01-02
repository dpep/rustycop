//! A run that corrects. Our linter makes its corrections in memory, and here it
//! shows whether RuboCop's loop would have made the same: when none of its cops
//! has a correction on any version of the text. Otherwise it corrects the file.

use super::facts::Facts;
use super::record::Part;
use super::route::{self, Shared};
use super::wire::{self, Block};
use super::{Ask, Failed, Fallback, Item, Listener, OnlyHere, Project, Settled, Work, asked};
use crate::cli::lint::{FileReport, Rewrite, SYNTAX, Target, left_to_correct};
use crate::engine::Correcting;
use std::ops::{ControlFlow, Range};

/// What a file waits for.
enum Step {
    Done(Box<FileReport>),
    /// Results of RuboCop's share, to go with ours.
    Share(Box<FileReport>),
    /// RuboCop's results for all of it. It lacks a cop, so it can't correct it.
    Whole(Box<OnlyHere>),
    /// RuboCop's corrections.
    Correct {
        original: Vec<u8>,
        /// Where to keep the results if there is nothing to correct after all.
        lint: Option<Box<Ask>>,
    },
}

/// A file that our linter corrected.
struct Corrected {
    /// Among the items.
    place: usize,
    report: FileReport,
    /// Its texts after each round, among the versions.
    versions: Range<usize>,
}

/// The files of a run, and how far each is.
struct Files {
    items: Vec<Item>,
    shared: Vec<Shared>,
    steps: Vec<Step>,
}

impl Fallback<'_> {
    pub(super) fn correct(
        &mut self,
        targets: &[Target],
        project: &mut dyn Project,
        listener: Listener<'_>,
        mode: Correcting,
    ) -> Result<(), Failed> {
        let Listener { started, each } = listener;
        let facts_key = self.facts_key();
        let mut facts = match self.known_facts(&facts_key, project) {
            Some(facts) => facts,
            None => self.greet(&facts_key, None, project)?,
        };
        let mut files = self.first_steps(targets, &facts, project, mode)?;
        let waits = |step: &Step| !matches!(step, Step::Done(_));
        if self.child.is_none() && files.steps.iter().any(waits) {
            let now = self.greet(&facts_key, Some(&facts), project)?;
            if now.text != facts.text {
                facts = now;
                files = self.first_steps(targets, &facts, project, mode)?;
            }
        }
        let Files {
            mut items,
            shared,
            mut steps,
        } = files;
        for shared in &shared {
            self.summary.cops.extend(shared.reasons());
        }
        self.summary.targets = items.len();
        self.summary.asked = asked(&items);
        started(items.len(), &facts.corrections)?;

        let candidates = self.unchecked(&shared, &facts);
        let mut check = self.check(&candidates, &items, &facts);
        // Files that only RuboCop can judge, so that there is nothing to compare.
        let mut alone: Vec<usize> = Vec::new();
        let mut shown = 0;
        let mut show = |steps: &mut [Step], items: &[Item]| {
            while let Some(Step::Done(report)) = steps.get_mut(shown) {
                let report = std::mem::take(&mut **report);
                each(&items[shown].target, report)?;
                shown += 1;
            }
            ControlFlow::Continue(())
        };
        loop {
            if show(&mut steps, &items).is_break() || !steps.iter().any(waits) {
                return Ok(());
            }
            let mut text = String::new();
            for (item, step) in items.iter().zip(&steps) {
                match (step, &item.work) {
                    (Step::Correct { .. }, _) => {
                        let kind = match mode {
                            Correcting::Safe => "correct",
                            Correcting::All => "correct_all",
                        };
                        wire::line(&mut text, [kind, &item.target.path]);
                        self.summary.inspected += 1;
                        self.summary.correcting += 1;
                    }
                    (Step::Share(_) | Step::Whole(_), Work::Ask(ask)) => {
                        self.question(&mut text, item, ask);
                    }
                    _ => {}
                }
            }
            let mut answers = self.send(&text)?;
            for i in 0..items.len() {
                if !waits(&steps[i]) {
                    continue;
                }
                let step = std::mem::replace(&mut steps[i], Step::Done(Box::default()));
                let item = &mut items[i];
                steps[i] = if let Step::Correct { original, lint } = step {
                    let block = self.hear(&mut answers, item)?;
                    self.corrected(item, block, original, lint, mode, &facts)
                } else {
                    let Work::Ask(ask) = std::mem::replace(&mut item.work, Work::Nothing) else {
                        unreachable!("it waits for an answer");
                    };
                    let block = self.answer(&mut answers, item, &ask, &facts)?;
                    let settled = match step {
                        Step::Whole(ours) => Settled::Done(ours.beside(block)),
                        Step::Share(report) => {
                            if let Some(check) = &mut check {
                                check.hear(i, &block);
                            }
                            self.settle(item, Some(block), &shared, &facts, Some(*report))
                        }
                        _ => unreachable!("handled above"),
                    };
                    if matches!(settled, Settled::Again(_)) {
                        alone.push(i);
                    }
                    self.judge(item, settled, mode, &facts)
                };
                if show(&mut steps[..=i], &items).is_break() {
                    return Ok(());
                }
            }
            self.round_is_over(&answers)?;
            if let Some(check) = check.take() {
                let cops_of = |i: usize| match &items[i] {
                    _ if alone.contains(&i) => (0, &[][..]),
                    item => (
                        item.group.unwrap_or_default(),
                        item.cops.as_deref().unwrap_or_default(),
                    ),
                };
                self.keep_verdicts(check.finish(&candidates, cops_of), &facts);
            }
        }
    }

    /// Lints and corrects here, and finds out what is left for RuboCop.
    fn first_steps(
        &mut self,
        targets: &[Target],
        facts: &Facts,
        project: &mut dyn Project,
        mode: Correcting,
    ) -> Result<Files, Failed> {
        let shared = self.share(facts);
        let mut items = self.plan(targets, facts, &shared, project)?;
        self.interpret(&mut items, &shared, facts, true);
        let mut reports: Vec<Option<FileReport>> = targets.iter().map(|_| None).collect();
        let mut each = |i: usize, report| {
            reports[i] = Some(report);
            ControlFlow::Continue(())
        };
        let request = self.settings.request;
        self.linter
            .lint(targets, request, &mut each)
            .map_err(Failed::Native)?;

        let mut steps = Vec::with_capacity(items.len());
        let mut versions: Vec<Item> = Vec::new();
        let mut all_corrected = Vec::new();
        for (place, item) in items.iter_mut().enumerate() {
            let report = item.native.and_then(|i| reports[i].take());
            let whole = item.whole.is_some() || report.is_none();
            steps.push(
                match (report, std::mem::replace(&mut item.work, Work::Nothing)) {
                    (report, Work::Ask(ask)) if whole => {
                        let ours = report.map(|report| {
                            let only_here = self.only_here(facts);
                            OnlyHere::of(report, &only_here, item)
                        });
                        self.whole(item, ours.unwrap_or_default(), ask, facts)
                    }
                    (Some(report), work) if !whole => {
                        match self.obstacle(item, &report, &work, mode, facts) {
                            Some(why) => self.hand_over(item, &why, facts),
                            None if report.rewrite.is_some() => {
                                let first = versions.len();
                                let rewrite = report.rewrite.iter();
                                for text in rewrite.flat_map(|rewrite| &rewrite.versions) {
                                    versions.push(self.version(item, text.clone(), &shared, facts));
                                }
                                all_corrected.push(Corrected {
                                    place,
                                    report,
                                    versions: first..versions.len(),
                                });
                                Step::Done(Box::default())
                            }
                            None if matches!(work, Work::Ask(_)) => {
                                item.work = work;
                                Step::Share(Box::new(report))
                            }
                            None => {
                                let block = known(work);
                                let settled =
                                    self.settle(item, block, &shared, facts, Some(report));
                                self.judge(item, settled, mode, facts)
                            }
                        }
                    }
                    (report, work) => {
                        let settled = self.settle(item, known(work), &shared, facts, report);
                        self.judge(item, settled, mode, facts)
                    }
                },
            );
        }

        self.interpret(&mut versions, &shared, facts, false);
        for corrected in all_corrected {
            let item = &mut items[corrected.place];
            let versions = &mut versions[corrected.versions];
            let works = versions.iter().map(|version| &version.work);
            let why = works.filter_map(|work| objection(work, mode)).next();
            steps[corrected.place] = if let Some(why) = why {
                self.hand_over(item, &why, facts)
            } else {
                let last = versions.last_mut().expect("a round for each version");
                let block = known(std::mem::replace(&mut last.work, Work::Nothing));
                match self.settle(last, block, &shared, facts, Some(corrected.report)) {
                    Settled::Done(report) => self.judge(item, Settled::Done(report), mode, facts),
                    Settled::Again(_) => self.hand_over(item, "", facts),
                }
            };
        }
        Ok(Files {
            items,
            shared,
            steps,
        })
    }

    /// The file with another text, and what is known of it.
    fn version(
        &self,
        item: &Item,
        text: std::sync::Arc<str>,
        shared: &[Shared],
        facts: &Facts,
    ) -> Item {
        let bytes = text.as_bytes().to_vec();
        let mut version = Item {
            target: Target {
                text: Some(text),
                ..item.target.clone()
            },
            native: item.native,
            group: item.group,
            whole: None,
            cops: None,
            work: Work::Nothing,
        };
        let group = item.group.expect("our linter's files have one");
        (version.work, version.cops) = self.look_up_share(&version, &shared[group], facts, &bytes);
        version
    }

    /// Why RuboCop has to correct the file, as far as its first text shows.
    fn obstacle(
        &self,
        item: &Item,
        report: &FileReport,
        work: &Work,
        mode: Correcting,
        facts: &Facts,
    ) -> Option<String> {
        let enabled = &facts.views[item.group?].enabled;
        let mut moody = facts.moody.iter().filter(|cop| enabled.contains(*cop));
        if let Some(cop) = moody.find(|cop| route::may_apply(&item.target, cop)) {
            return Some(format!("{cop} may find something else while it corrects"));
        }
        if report.left.is_some() {
            return report.left.clone();
        }
        report.rewrite.as_ref()?;
        let mut corrected = report.offenses.iter().filter(|o| o.corrected.is_some());
        match corrected.find(|offense| facts.changed.contains_key(&*offense.cop)) {
            Some(offense) => Some(format!("other code changes {}", offense.cop)),
            None => objection(work, mode),
        }
    }

    fn judge(
        &mut self,
        item: &mut Item,
        settled: Settled,
        mode: Correcting,
        facts: &Facts,
    ) -> Step {
        match settled {
            Settled::Done(report) => match left_to_correct(&report.offenses, mode) {
                Some(why) => self.hand_over(item, &why, facts),
                None => Step::Done(Box::new(report)),
            },
            Settled::Again(ours) => match self.look_up(item, Part::Whole, facts) {
                Work::Ask(ask) => self.whole(item, ours, ask, facts),
                work => {
                    let report = ours.beside(known(work).unwrap_or_default());
                    self.judge(item, Settled::Done(report), mode, facts)
                }
            },
        }
    }

    fn whole(&self, item: &mut Item, ours: OnlyHere, ask: Box<Ask>, facts: &Facts) -> Step {
        if self.lacks(item, facts).is_some() {
            item.work = Work::Ask(ask);
            return Step::Whole(Box::new(ours));
        }
        Step::Correct {
            original: self.bytes(item),
            lint: Some(ask),
        }
    }

    /// A cop for the file that RuboCop can't run.
    fn lacks(&self, item: &Item, facts: &Facts) -> Option<String> {
        let mut only_here = self.only_here(facts).into_iter();
        only_here.find(|cop| route::may_apply(&item.target, cop))
    }

    /// Leaves the file to RuboCop. `why` is empty if that is counted already.
    fn hand_over(&mut self, item: &Item, why: &str, facts: &Facts) -> Step {
        if !why.is_empty() {
            *self.summary.whole.entry(why.into()).or_default() += 1;
        }
        if let Some(cop) = self.lacks(item, facts) {
            let why = format!("RuboCop has to correct the file, and lacks the cop: {why}");
            return Step::Done(Box::new(FileReport {
                errors: vec![super::failed(&cop, &item.target.path, &why)],
                ..FileReport::default()
            }));
        }
        Step::Correct {
            original: self.bytes(item),
            lint: None,
        }
    }

    /// The report of a file that RuboCop corrected, unless it had nothing to correct.
    fn corrected(
        &self,
        item: &Item,
        mut block: Block,
        original: Vec<u8>,
        lint: Option<Box<Ask>>,
        mode: Correcting,
        facts: &Facts,
    ) -> Step {
        let rewrite = block.rewrite.take().map(|new| Rewrite {
            original,
            new,
            versions: Vec::new(),
        });
        if let Some(ask) = lint
            && rewrite.is_none()
            && left_to_correct(&block.offenses, mode).is_none()
        {
            block = self.keep(item, &ask, block, facts);
        }
        Step::Done(Box::new(FileReport {
            rewrite,
            ..OnlyHere::default().beside(block)
        }))
    }
}

fn known(work: Work) -> Option<Block> {
    match work {
        Work::Known(block) => Some(*block),
        Work::Nothing | Work::Ask(_) => None,
    }
}

/// Why our corrections may not be all, by what is known of RuboCop's share of a text.
fn objection(work: &Work, mode: Correcting) -> Option<String> {
    match work {
        Work::Nothing => None,
        Work::Ask(ask) => {
            let left = ask.partly.iter().flat_map(|partly| &partly.left);
            let cops: Vec<&str> = left.map(|(cop, _)| cop.as_str()).collect();
            Some(match cops[..] {
                [] => "only RuboCop can tell whether its cops correct them".into(),
                [cop] => format!("only RuboCop can tell whether {cop} corrects them"),
                [cop, ..] => format!(
                    "only RuboCop can tell whether {cop} and others, {} in all, correct them",
                    cops.len()
                ),
            })
        }
        Work::Known(block) if !block.errors.is_empty() => Some("a cop failed".into()),
        Work::Known(block) if block.offenses.iter().any(|o| *o.cop == *SYNTAX) => {
            Some("it and rustycop disagree on whether they parse".into())
        }
        Work::Known(block) => left_to_correct(&block.offenses, mode),
    }
}
