//! A run that corrects. Our linter makes its corrections in memory, and here it
//! shows whether RuboCop's loop would have made the same: when none of its cops
//! has a correction on any version of the text. Otherwise it corrects the file.

use super::facts::Facts;
use super::record::Part;
use super::route::{self, Shared};
use super::wire::{self, Block};
use super::{
    Answers, Ask, Asked, Failed, Fallback, Item, Listener, OnlyHere, Project, Settled, Text, Work,
    asked, question,
};
use crate::cli::lint::{FileReport, Rewrite, SYNTAX, Target, left_to_correct};
use crate::config::Value;
use crate::engine::Correcting;
use std::ops::ControlFlow;
use std::sync::Arc;

/// What a file waits for.
enum Step {
    Done(Box<FileReport>),
    /// What RuboCop's share of the cops says of its texts.
    Texts(Box<Texts>),
    /// Our linter, on the text without directives that were redundant.
    Cleaned(Box<Cleaned>),
    /// RuboCop's results for all of it. It lacks a cop, so it can't correct it.
    Whole(Box<OnlyHere>),
    /// RuboCop's corrections.
    Correct {
        original: Vec<u8>,
        /// Where to keep the results if there is nothing to correct after all.
        lint: Option<Box<Ask>>,
    },
}

/// A file that our linter may have corrected.
struct Texts {
    report: FileReport,
    /// The original, and what each round made of it once that is looked up.
    items: Vec<Item>,
    /// How many of the corrected texts were settled before directives went.
    settled: usize,
}

/// A file as RuboCop's `add_redundant_disables` has it before it starts again.
struct Cleaned {
    /// With the corrected offenses alone.
    report: FileReport,
    original: Vec<u8>,
    /// All the corrected texts, this one last.
    versions: Vec<Arc<str>>,
}

impl Texts {
    fn corrected(&self) -> &[Arc<str>] {
        let rewrite = self.report.rewrite.as_ref();
        rewrite.map_or(&[], |it| &it.versions[self.settled..])
    }

    fn are_all(&self) -> bool {
        self.items.len() > self.corrected().len()
    }

    fn waits(&self) -> bool {
        self.items
            .iter()
            .any(|item| matches!(item.work, Work::Ask(_)))
    }

    /// Why our corrections are not all, if it is known.
    fn objection(&self, mode: Correcting) -> Option<String> {
        self.items
            .iter()
            .find_map(|item| objection(&item.work, mode))
    }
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
            mut shared,
            mut steps,
        } = files;
        for shared in &shared {
            self.summary.cops.extend(shared.reasons());
        }
        self.summary.targets = items.len();
        self.summary.asked = Some(Asked::new());
        started(items.len(), &facts.corrections)?;

        let candidates = self.unchecked(&shared, &facts);
        let mut check = self.check(&candidates, &items, &facts);
        // Files that only RuboCop can judge, so that there is nothing to compare.
        let mut alone: Vec<usize> = Vec::new();
        let mut inspected = vec![false; items.len()];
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
            // While cops are compared, files have to stay as they are.
            let is_over = !steps.iter().any(waits);
            if (is_over || check.is_none()) && show(&mut steps, &items).is_break() || is_over {
                return Ok(());
            }
            let mut text = String::new();
            for ((item, step), inspected) in items.iter().zip(&steps).zip(&mut inspected) {
                let is_first = !std::mem::replace(inspected, true);
                match step {
                    Step::Done(_) => *inspected = !is_first,
                    Step::Correct { .. } => {
                        let kind = match mode {
                            Correcting::Safe => "correct",
                            Correcting::All => "correct_all",
                        };
                        wire::line(&mut text, [kind, &item.target.path]);
                        self.summary.correcting += 1;
                    }
                    Step::Whole(_) => ask_about(&mut text, item),
                    Step::Cleaned(_) => unreachable!("`complete` lints it"),
                    Step::Texts(texts) => {
                        texts
                            .items
                            .iter()
                            .for_each(|item| ask_about(&mut text, item));
                        if is_first {
                            count(&mut self.summary.asked, asked(&texts.items));
                        }
                    }
                }
                self.summary.inspected += usize::from(is_first && *inspected);
            }
            let mut answers = self.send(&text)?;
            let mut incomplete = Vec::new();
            for i in 0..items.len() {
                if !waits(&steps[i]) {
                    continue;
                }
                let item = &mut items[i];
                let step = match std::mem::replace(&mut steps[i], Step::Done(Box::default())) {
                    Step::Done(_) => unreachable!("it waits for an answer"),
                    Step::Correct { original, lint } => {
                        let block = self.hear(&mut answers, item)?;
                        self.corrected(item, block, original, lint, mode, &facts)
                    }
                    Step::Whole(ours) => {
                        self.hear_about(&mut answers, item, &facts)?;
                        let block = known(std::mem::replace(&mut item.work, Work::Nothing));
                        let settled = Settled::Done(ours.beside(block.unwrap_or_default()));
                        self.judge(item, settled, mode, &facts)
                    }
                    Step::Texts(mut texts) => {
                        for item in &mut texts.items {
                            self.hear_about(&mut answers, item, &facts)?;
                        }
                        if let (Some(check), Work::Known(block)) =
                            (&mut check, &texts.items[0].work)
                        {
                            check.hear(i, block);
                        }
                        if texts.are_all() || texts.objection(mode).is_some() {
                            let (step, is_alone) =
                                self.conclude(item, *texts, &shared, &facts, mode);
                            if is_alone {
                                alone.push(i);
                            }
                            step
                        } else {
                            incomplete.push(i);
                            Step::Texts(texts)
                        }
                    }
                    Step::Cleaned(_) => unreachable!("`complete` lints it"),
                };
                if matches!(step, Step::Cleaned(_)) {
                    incomplete.push(i);
                }
                steps[i] = step;
                if check.is_none() && show(&mut steps[..=i], &items).is_break() {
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
                shared = self.share(&facts);
            }
            self.complete(incomplete, &mut items, &mut steps, &shared, &facts, mode)?;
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
        let asks = |item: &Item| matches!(item.work, Work::Ask(_));
        if self.child.is_none() && items.iter().any(asks) {
            // It takes longer to start than we take for the files.
            self.starting = Some(self.start(Some(facts)));
        }
        let mut reports: Vec<Option<FileReport>> = targets.iter().map(|_| None).collect();
        let mut each = |i: usize, report| {
            reports[i] = Some(report);
            ControlFlow::Continue(())
        };
        let request = self.settings.request;
        self.linter
            .lint(targets, request, &mut each)
            .map_err(Failed::Native)?;

        // Afterwards more cops may run here, so the other texts can wait for that.
        let compares = self
            .unchecked(&shared, facts)
            .iter()
            .any(|cops| !cops.is_empty());
        let mut steps = Vec::with_capacity(items.len());
        let mut incomplete = Vec::new();
        for (place, item) in items.iter_mut().enumerate() {
            let report = item.native.and_then(|i| reports[i].take());
            let reason = report.as_ref().and_then(|it| it.unsupported.as_ref());
            self.summary.note_panic(item, reason);
            let whole = item.whole.is_some() || report.is_none();
            let work = std::mem::replace(&mut item.work, Work::Nothing);
            let step = match (report, work) {
                (report, Work::Ask(ask)) if whole => {
                    let ours = report.map(|report| {
                        let only_here = self.only_here(facts);
                        OnlyHere::of(report, &only_here, item)
                    });
                    self.whole(item, ours.unwrap_or_default(), ask, facts)
                }
                (Some(report), work) if !whole => {
                    let why = self.obstacle(item, &report, mode, facts);
                    let why = why.or_else(|| {
                        report.rewrite.as_ref()?;
                        objection(&work, mode)
                    });
                    let changes = report.rewrite.is_some() || matches!(work, Work::Ask(_));
                    let why = why.or_else(|| self.turn(item, facts).filter(|_| changes));
                    let original = Item {
                        work,
                        ..item.clone()
                    };
                    let texts = Texts {
                        report,
                        items: vec![original],
                        settled: 0,
                    };
                    match why {
                        Some(why) => self.hand_over(item, &why, facts),
                        None if texts.waits() && (compares || texts.are_all()) => {
                            Step::Texts(Box::new(texts))
                        }
                        None if texts.are_all() => {
                            self.conclude(item, texts, &shared, facts, mode).0
                        }
                        None => {
                            incomplete.push(place);
                            Step::Texts(Box::new(texts))
                        }
                    }
                }
                (report, work) => {
                    let settled = self.settle(item, known(work), &shared, facts, report);
                    self.judge(item, settled, mode, facts)
                }
            };
            if matches!(step, Step::Cleaned(_)) {
                incomplete.push(place);
            }
            steps.push(step);
        }
        self.complete(incomplete, &mut items, &mut steps, &shared, facts, mode)?;
        Ok(Files {
            items,
            shared,
            steps,
        })
    }

    /// Brings files as far as they get without RuboCop.
    fn complete(
        &mut self,
        mut places: Vec<usize>,
        items: &mut [Item],
        steps: &mut [Step],
        shared: &[Shared],
        facts: &Facts,
        mode: Correcting,
    ) -> Result<(), Failed> {
        while !places.is_empty() {
            self.lint_cleaned(&places, items, steps, facts, mode)?;
            self.look_up_corrected(&places, items, steps, shared, facts, mode);
            places.retain(|&place| matches!(steps[place], Step::Cleaned(_)));
        }
        Ok(())
    }

    fn lint_cleaned(
        &mut self,
        places: &[usize],
        items: &[Item],
        steps: &mut [Step],
        facts: &Facts,
        mode: Correcting,
    ) -> Result<(), Failed> {
        let (mut targets, mut files) = (Vec::new(), Vec::new());
        for &place in places {
            let Step::Cleaned(_) = &steps[place] else {
                continue;
            };
            let step = std::mem::replace(&mut steps[place], Step::Done(Box::default()));
            if let Step::Cleaned(file) = step {
                targets.push(Target {
                    text: file.versions.last().cloned(),
                    ..items[place].target.clone()
                });
                files.push((place, *file));
            }
        }
        if files.is_empty() {
            return Ok(());
        }
        let mut reports = Vec::with_capacity(files.len());
        let mut each = |_, report| {
            reports.push(report);
            ControlFlow::Continue(())
        };
        let request = self.settings.request;
        self.linter
            .lint(&targets, request, &mut each)
            .map_err(Failed::Native)?;
        for ((place, file), mut report) in files.into_iter().zip(reports) {
            let item = &items[place];
            let Cleaned {
                report: before,
                original,
                mut versions,
            } = file;
            let settled = versions.len() - 1;
            versions.extend(report.rewrite.take().into_iter().flat_map(|it| it.versions));
            let last = versions.last().expect("the cleaned one at least");
            report.rewrite = Some(Rewrite {
                original,
                new: last.as_bytes().into(),
                versions,
            });
            self.summary.note_panic(item, report.unsupported.as_ref());
            let why = self.obstacle(item, &report, mode, facts);
            steps[place] = match why.or(report.unsupported.take()) {
                Some(why) => self.hand_over(item, &why, facts),
                None => {
                    let offenses = std::mem::take(&mut report.offenses);
                    report.offenses = before.offenses;
                    report.offenses.extend(offenses);
                    Step::Texts(Box::new(Texts {
                        report,
                        // Its original is looked at already.
                        items: vec![Item {
                            work: Work::Nothing,
                            ..item.clone()
                        }],
                        settled,
                    }))
                }
            };
        }
        Ok(())
    }

    /// Looks up the corrected texts of some files, and settles those that wait for nothing.
    fn look_up_corrected(
        &mut self,
        places: &[usize],
        items: &mut [Item],
        steps: &mut [Step],
        shared: &[Shared],
        facts: &Facts,
        mode: Correcting,
    ) {
        let (mut passing, mut last) = (Vec::new(), Vec::new());
        for &place in places {
            let Step::Texts(texts) = &steps[place] else {
                continue;
            };
            let (texts, settled) = (texts.corrected(), texts.settled);
            for (round, text) in texts.iter().enumerate() {
                let is_last = round + 1 == texts.len();
                let list = if is_last { &mut last } else { &mut passing };
                let which = Text::Corrected {
                    number: settled + round,
                    is_last,
                };
                let item = self.corrected_item(&items[place], text, which, shared, facts, mode);
                list.push((place, item));
            }
        }
        // Apart, as each has one team of cops, and passing texts need fewer.
        for list in [passing, last] {
            let (places, mut list): (Vec<usize>, Vec<Item>) = list.into_iter().unzip();
            self.interpret(&mut list, shared, facts, false);
            for (place, item) in places.into_iter().zip(list) {
                if let Step::Texts(texts) = &mut steps[place] {
                    texts.items.push(item);
                }
            }
        }
        for &place in places {
            let step = std::mem::replace(&mut steps[place], Step::Done(Box::default()));
            steps[place] = match step {
                Step::Texts(texts) if !texts.waits() || texts.objection(mode).is_some() => {
                    self.conclude(&mut items[place], *texts, shared, facts, mode)
                        .0
                }
                step => step,
            };
        }
    }

    /// The file with another text, and what is known of it.
    fn corrected_item(
        &self,
        item: &Item,
        text: &Arc<str>,
        which: Text,
        shared: &[Shared],
        facts: &Facts,
        mode: Correcting,
    ) -> Item {
        let mut corrected = Item {
            target: Target {
                text: Some(text.clone()),
                ..item.target.clone()
            },
            text: which,
            cops: None,
            work: Work::Nothing,
            ..item.clone()
        };
        let shared = &shared[item.group.expect("our linter's files have one")];
        let (work, mut cops) = self.look_up_share(&corrected, shared, facts, text.as_bytes());
        corrected.work = work;
        if which.is_passing()
            && let Some(cops) = &mut cops
        {
            cops.retain(|cop| may_correct(cop, &item.target, facts, mode));
            if cops.is_empty() {
                corrected.work = Work::Nothing;
            }
        }
        corrected.cops = cops;
        corrected
    }

    /// What becomes of a file when RuboCop's share of its texts is known. Also whether only
    /// RuboCop can judge it.
    fn conclude(
        &mut self,
        item: &mut Item,
        texts: Texts,
        shared: &[Shared],
        facts: &Facts,
        mode: Correcting,
    ) -> (Step, bool) {
        let has_rewrite = texts.report.rewrite.is_some();
        if has_rewrite && let Some(why) = texts.objection(mode) {
            return (self.hand_over(item, &why, facts), false);
        }
        let mut items = texts.items;
        let mut last = items.pop().expect("the original at least");
        let block = known(std::mem::replace(&mut last.work, Work::Nothing));
        let settled = self.settle(&last, block, shared, facts, Some(texts.report));
        let is_alone = matches!(settled, Settled::Again(_));
        let step = match settled {
            Settled::Again(_) if has_rewrite => self.hand_over(item, "", facts),
            settled => self.judge(item, settled, mode, facts),
        };
        (step, is_alone)
    }

    /// Takes RuboCop's answer on an item that has a question.
    fn hear_about(
        &mut self,
        answers: &mut Answers,
        item: &mut Item,
        facts: &Facts,
    ) -> Result<(), Failed> {
        if let Work::Ask(ask) = &item.work {
            let ask = ask.clone();
            let block = self.answer(answers, item, &ask, facts)?;
            item.work = Work::Known(Box::new(block));
        }
        Ok(())
    }

    /// Why RuboCop has to correct the file, as far as our report shows.
    fn obstacle(
        &self,
        item: &Item,
        report: &FileReport,
        mode: Correcting,
        facts: &Facts,
    ) -> Option<String> {
        let enabled = &facts.views[item.group?].enabled;
        let mut moody = facts.moody.iter().filter(|cop| enabled.contains(*cop));
        if let Some(cop) = moody.find(|cop| may_correct(cop, &item.target, facts, mode)) {
            return Some(format!("{cop} may find something else while it corrects"));
        }
        if report.left.is_some() {
            return report.left.clone();
        }
        report.rewrite.as_ref()?;
        let mut corrected = report.offenses.iter().filter(|o| o.corrected.is_some());
        let offense = corrected.find(|offense| facts.changed.contains_key(&*offense.cop))?;
        Some(format!("other code changes {}", offense.cop))
    }

    fn judge(
        &mut self,
        item: &mut Item,
        settled: Settled,
        mode: Correcting,
        facts: &Facts,
    ) -> Step {
        match settled {
            Settled::Done(mut report) => {
                if let Some(text) = report.remove_directives(mode) {
                    return self.cleaned(item, report, text, facts);
                }
                match left_to_correct(&report.offenses, mode) {
                    Some(why) => self.hand_over(item, &why, facts),
                    None => Step::Done(Box::new(report)),
                }
            }
            Settled::Again(ours) => match self.look_up(item, Part::Whole, facts) {
                Work::Ask(ask) => self.whole(item, ours, ask, facts),
                work => {
                    let report = ours.beside(known(work).unwrap_or_default());
                    self.judge(item, Settled::Done(report), mode, facts)
                }
            },
        }
    }

    fn cleaned(
        &mut self,
        item: &Item,
        mut report: FileReport,
        text: Arc<str>,
        facts: &Facts,
    ) -> Step {
        let (original, mut versions) = match report.rewrite.take() {
            Some(rewrite) => (rewrite.original, rewrite.versions),
            None => (self.bytes(item), Vec::new()),
        };
        if original == text.as_bytes() || versions.contains(&text) {
            return self.hand_over(item, "the corrections go round in circles", facts);
        }
        if let Some(why) = self.turn(item, facts) {
            return self.hand_over(item, &why, facts);
        }
        versions.push(text);
        Step::Cleaned(Box::new(Cleaned {
            report,
            original,
            versions,
        }))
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

    /// Why RuboCop has to correct the file when its turn comes: in a serial run its cops
    /// have to see every text of a file before they see the next file.
    fn turn(&self, item: &Item, facts: &Facts) -> Option<String> {
        let is_needed = self.is_serial && item.is_shared && self.lacks(item, facts).is_none();
        is_needed.then(|| "RuboCop inspects files one by one with these options".into())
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

/// Why our corrections are not all, by what RuboCop's share says of a text.
fn objection(work: &Work, mode: Correcting) -> Option<String> {
    let Work::Known(block) = work else {
        return None;
    };
    if !block.errors.is_empty() {
        return Some("a cop failed".into());
    }
    if block.offenses.iter().any(|o| *o.cop == *SYNTAX) {
        return Some("it and RustyCop disagree on whether they parse".into());
    }
    left_to_correct(&block.offenses, mode)
}

/// Whether the cop might correct something in the file, as RuboCop's `autocorrect?`.
fn may_correct(cop: &str, target: &Target, facts: &Facts, mode: Correcting) -> bool {
    if !route::may_apply(target, cop) || facts.corrections.get(cop) == Some(&None) {
        return false;
    }
    let options = target.cops.config.for_cop(cop);
    let is_off = |key: &str| options.get(key) == Some(&Value::Bool(false));
    !is_off("AutoCorrect")
        && (mode == Correcting::All || !is_off("Safe") && !is_off("SafeAutoCorrect"))
}

fn ask_about(text: &mut String, item: &Item) {
    if let Work::Ask(ask) = &item.work {
        question(text, item, ask);
    }
}

/// Adds a file to the cops that RuboCop was needed for.
fn count(all: &mut Option<Asked>, of_file: Option<Asked>) {
    let (Some(known), Some(of_file)) = (all.as_mut(), of_file) else {
        *all = None;
        return;
    };
    for (cop, reasons) in of_file {
        let known = known.entry(cop).or_default();
        for reason in reasons.into_keys() {
            *known.entry(reason).or_default() += 1;
        }
    }
}
