//! Runs that never start Ruby: RuboCop's part of a file is what it said of it
//! before, and what the cops that may run here find. Nobody confirms that, so
//! the user hears which cops it is from, and which cops nobody asked.

use super::cache::Digest;
use super::facts::Facts;
use super::record::Part;
use super::route::Shared;
use super::wire::Block;
use super::{
    Failed, Fallback, Item, Listener, OnlyHere, Project, Reports, Work, fail_for_handing_over,
    why_again,
};
use crate::cli::lint::{FileReport, SYNTAX, Target, switched_off};
use std::collections::BTreeSet;

/// What is open after such a run.
#[derive(Debug, Default)]
pub(crate) struct Known {
    /// Cops that nobody ran on some file.
    pub(crate) unchecked: BTreeSet<String>,
    /// How many files that is about.
    pub(crate) files: usize,
    /// Cops with offenses that RuboCop hasn't confirmed.
    pub(crate) unconfirmed: BTreeSet<String>,
}

impl Fallback<'_> {
    /// `None` if RuboCop has yet to look at the project as it is. Then `listener`
    /// has heard nothing.
    pub(crate) fn lint_known(
        mut self,
        targets: &[Target],
        project: &mut dyn Project,
        listener: Listener<'_>,
    ) -> Result<Option<Known>, Failed> {
        // Cops are interpreted as the reference would call them.
        if self.settings.version.is_some() {
            return Ok(None);
        }
        let Some(facts) = self.latest_facts(project) else {
            return Ok(None);
        };
        self.without_ruby = true;
        let mut known = Known::default();
        self.beside_ours(targets, |this, reports| {
            this.merge_known(targets, &facts, project, listener, reports, &mut known)
        })?;
        Ok(Some(known))
    }

    fn merge_known(
        &mut self,
        targets: &[Target],
        facts: &Facts,
        project: &mut dyn Project,
        listener: Listener<'_>,
        mut reports: Reports,
        known: &mut Known,
    ) -> Result<(), Failed> {
        let shared = self.share(facts);
        let mut items = self.plan(targets, facts, &shared, project)?;
        for item in &mut items {
            // Where a directive switches cops on, the usual ones still count.
            if let (Some(group), None, Work::Ask(_)) = (item.group, &item.whole, &item.work) {
                let usual = || shared[group].usual_cops(&item.target);
                item.cops.get_or_insert_with(usual);
            }
        }
        self.interpret(&mut items, &shared, facts, false);
        (listener.started)(items.len(), &facts.corrections)?;
        for item in &items {
            let report = item.native.map(|native| reports.take(native)).transpose()?;
            let report = self.add_known(item, &shared, facts, report, known);
            if (listener.each)(&item.target, report).is_break() {
                break;
            }
        }
        Ok(())
    }

    fn add_known(
        &self,
        item: &Item,
        shared: &[Shared],
        facts: &Facts,
        report: Option<FileReport>,
        known: &mut Known,
    ) -> FileReport {
        let only_here = self.only_here(facts);
        let whole = |work: &Work| match work {
            Work::Known(block) => Some((**block).clone()),
            _ => None,
        };
        let (Some(mut report), Some(group)) = (report, item.group) else {
            return match whole(&item.work) {
                Some(block) => OnlyHere::default().beside(block),
                None => FileReport {
                    unsupported: Some("a plugin of RuboCop's added it".into()),
                    ..FileReport::default()
                },
            };
        };
        let shared = &shared[group];
        let (block, mut left) = match item.whole {
            Some(_) => (None, shared.usual_cops(&item.target)),
            None => known.share(item, shared),
        };
        if matches!(item.work, Work::Ask(_)) {
            left.extend(self.switched_on(item, shared));
        }
        let again = why_again(&report, block.as_ref(), shared, facts, &only_here);
        let alone = match (&item.whole, again) {
            (Some(_), _) => whole(&item.work),
            (None, Some(_)) => whole(&self.look_up(item, Part::Whole, facts)),
            (None, None) => None,
        };
        if let Some(block) = alone {
            return OnlyHere::of(report, &only_here, item).beside(block);
        }
        fail_for_handing_over(&mut report, &only_here, item);
        self.join(&mut report, item, block, facts);
        let ran = |cop: &str| !left.iter().any(|name| name == cop);
        report.judge_directives(&ran, !shared.same_registry);
        known.files += usize::from(!left.is_empty());
        known.unchecked.extend(left);
        report
    }

    /// RuboCop's cops that only a directive in the file switches on.
    fn switched_on(&self, item: &Item, shared: &Shared) -> Vec<String> {
        let Target { path, cops, .. } = &item.target;
        let bytes = self.bytes(item);
        if shared.known_cops(&item.target, &bytes).is_some() {
            return Vec::new();
        }
        let usual = shared.usual_cops(&item.target);
        let (mut on, _) = switched_off(path, bytes, cops, SYNTAX);
        on.retain(|cop| !self.linter.has(cop) && !usual.contains(cop));
        on
    }

    /// The same answer as `known_facts`, whatever the environment and the other
    /// configs of the run that got it: an editor has neither of a terminal's.
    fn latest_facts(&self, project: &mut dyn Project) -> Option<Facts> {
        let pointers = self.groups.iter();
        let pointers = pointers.map(|group| self.cache.get(&self.pointer(&group.digest)));
        let pointers: Vec<String> = pointers.collect::<Option<_>>()?;
        let places = pointers.iter().map(|pointer| pointer.split_once(' '));
        let places: Vec<(&str, &str)> = places.collect::<Option<_>>()?;
        let (key, _) = *places.first()?;
        if places.iter().any(|(other, _)| *other != key) {
            return None;
        }
        let mut facts = self.known_facts(key, project)?;
        let mut views: Vec<_> = facts.views.drain(..).map(Some).collect();
        for (_, place) in places {
            let view = views.get_mut(place.parse::<usize>().ok()?)?.take()?;
            facts.views.push(view);
        }
        Some(facts)
    }

    /// Notes where the last answer about these configs is.
    pub(super) fn point_at(&self, key: &str) {
        for (i, group) in self.groups.iter().enumerate() {
            let (name, pointer) = (self.pointer(&group.digest), format!("{key} {i}"));
            if self.cache.get(&name).is_none_or(|known| known != pointer) {
                self.cache.put(&name, &pointer);
            }
        }
    }

    fn pointer(&self, config: &str) -> String {
        let mut digest = Digest::default();
        digest.add("latest facts").add(&self.context);
        digest.add(&self.settings.env.cwd).add(config).text()
    }
}

impl Known {
    /// What is known of a file's share, and the cops that are left.
    fn share(&mut self, item: &Item, shared: &Shared) -> (Option<Block>, Vec<String>) {
        let ask = match &item.work {
            Work::Nothing => return (None, Vec::new()),
            Work::Known(block) => return (Some((**block).clone()), Vec::new()),
            Work::Ask(ask) => ask,
        };
        if let Some(partly) = &ask.partly {
            let mut block = partly.block.clone();
            let mut left: Vec<String> = partly.left.iter().map(|(cop, _)| cop.clone()).collect();
            if let Some(findings) = &partly.findings {
                let ran = |cop: &String| partly.checked.contains(cop) && findings.is_settled(cop);
                let (found, others): (Vec<String>, Vec<String>) = left.into_iter().partition(ran);
                let unconfirmed = findings.unconfirmed(&found);
                block.offenses.extend(unconfirmed.offenses);
                block.allowed.extend(unconfirmed.allowed);
                self.unconfirmed.extend(found);
                left = others;
            }
            return (Some(block), left);
        }
        // Some of the cops may have said nothing since what they read has changed.
        let mut block = ask.record.clone().into_block();
        let left = match &ask.part {
            Part::Some(cops) => cops.clone(),
            _ => shared.usual_cops(&item.target),
        };
        if let Some(block) = &mut block {
            block
                .offenses
                .retain(|o| !left.iter().any(|cop| **cop == *o.cop));
            block
                .allowed
                .retain(|(of, _)| !left.iter().any(|cop| **cop == **of));
        }
        (block, left)
    }
}
