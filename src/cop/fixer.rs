//! The edits that fix one offense.
//!
//! Adapted from the parser gem's `Parser::Source::TreeRewriter` (MIT,
//! Copyright (c) whitequark and contributors), with the policies RuboCop's
//! `Corrector` sets. How edits at one place combine, and the order they come
//! out in, both show in RuboCop's output.

use crate::source::Span;

/// Edits refer to the source as it was: none of them sees another's result.
#[derive(Clone, Debug)]
pub struct Fixer {
    source_len: u32,
    /// Remembers a conflict instead of panicking.
    is_trial: bool,
    conflict: bool,
    /// Wider than any source, so that no edit is an edit of the root itself.
    root: Action,
}

/// What happens to one range. Children are inside it, in order, and apart.
#[derive(Clone, Debug)]
struct Action {
    at: Span,
    before: String,
    replacement: Option<String>,
    after: String,
    children: Vec<Action>,
}

/// # Panics
/// Every method that edits panics when the edit would undo another: two
/// different replacements of one range, or an insertion in a range that is
/// replaced. Like any panic in a cop, that loses the offense and is reported.
impl Fixer {
    pub(crate) fn new(source_len: u32) -> Self {
        Self {
            source_len,
            is_trial: false,
            conflict: false,
            root: Action::new(Span::new(0, u32::MAX)),
        }
    }

    /// The edited source, or `None` if the edits conflict.
    pub(crate) fn trial(source: &str, edit: impl FnOnce(&mut Self)) -> Option<String> {
        let mut fixer = Self::new(source.len() as u32);
        fixer.is_trial = true;
        edit(&mut fixer);
        (!fixer.conflict).then(|| fixer.apply(source))
    }

    #[track_caller]
    pub fn replace(&mut self, at: impl Into<Span>, text: impl Into<String>) {
        let mut action = Action::new(at.into());
        action.replacement = Some(text.into());
        self.add(action);
    }

    #[track_caller]
    pub fn remove(&mut self, at: impl Into<Span>) {
        self.replace(at, "");
    }

    /// Of two insertions before the same range, the later one goes first.
    #[track_caller]
    pub fn insert_before(&mut self, at: impl Into<Span>, text: impl Into<String>) {
        self.wrap(at, text, "");
    }

    /// Of two insertions after the same range, the later one goes last.
    #[track_caller]
    pub fn insert_after(&mut self, at: impl Into<Span>, text: impl Into<String>) {
        self.wrap(at, "", text);
    }

    #[track_caller]
    pub fn wrap(
        &mut self,
        at: impl Into<Span>,
        before: impl Into<String>,
        after: impl Into<String>,
    ) {
        let mut action = Action::new(at.into());
        action.before = before.into();
        action.after = after.into();
        self.add(action);
    }

    /// Removes `size` bytes before the range.
    #[track_caller]
    pub fn remove_preceding(&mut self, at: impl Into<Span>, size: u32) {
        let start = at.into().start;
        self.remove(Span::new(start - size, start));
    }

    /// Removes the first `size` bytes of the range.
    #[track_caller]
    pub fn remove_leading(&mut self, at: impl Into<Span>, size: u32) {
        let start = at.into().start;
        self.remove(Span::new(start, start + size));
    }

    /// Removes the last `size` bytes of the range.
    #[track_caller]
    pub fn remove_trailing(&mut self, at: impl Into<Span>, size: u32) {
        let end = at.into().end;
        self.remove(Span::new(end - size, end));
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.root.is_empty()
    }

    /// Adds another fix of the same source, keeping what each insertion was made
    /// for.
    ///
    /// # Errors
    /// When the two conflict, in words. What is left of this one is then useless.
    pub(crate) fn absorb(&mut self, other: Self) -> Result<(), String> {
        self.root.combine(other.root)
    }

    /// The edits in the order RuboCop lists them: an insertion on either side
    /// of a replacement is an edit of its own.
    pub(crate) fn into_edits(self) -> Vec<(Span, String)> {
        let mut edits = Vec::new();
        self.root.into_edits(&mut edits);
        edits
    }

    /// The source with the edits made.
    pub(crate) fn apply(self, source: &str) -> String {
        let mut out = String::with_capacity(source.len());
        let mut done = 0;
        for (at, text) in self.into_edits() {
            out.push_str(&source[done..at.start as usize]);
            out.push_str(&text);
            done = at.end as usize;
        }
        out.push_str(&source[done..]);
        out
    }

    #[track_caller]
    fn add(&mut self, action: Action) {
        let at = action.at;
        assert!(
            at.start <= at.end && at.end <= self.source_len,
            "an edit at {at:?} is outside the source"
        );
        if self.conflict {
            return;
        }
        if let Err(conflict) = self.root.combine(action) {
            assert!(self.is_trial, "{conflict}");
            self.conflict = true;
        }
    }
}

/// Why an edit can't be combined with those before it.
type Combined = Result<(), String>;

impl Action {
    fn new(at: Span) -> Self {
        Self {
            at,
            before: String::new(),
            replacement: None,
            after: String::new(),
            children: Vec::new(),
        }
    }

    fn is_empty(&self) -> bool {
        self.before.is_empty()
            && self.after.is_empty()
            && self.children.is_empty()
            && match &self.replacement {
                None => true,
                Some(text) => text.is_empty() && self.at.is_empty(),
            }
    }

    fn inserts(&self) -> bool {
        let replaces = self.replacement.as_ref().is_some_and(|r| !r.is_empty());
        !self.before.is_empty() || !self.after.is_empty() || replaces
    }

    fn into_edits(self, edits: &mut Vec<(Span, String)>) {
        if !self.before.is_empty() {
            edits.push((self.at.at_start(), self.before));
        }
        if let Some(text) = self.replacement {
            edits.push((self.at, text));
        }
        for child in self.children {
            child.into_edits(edits);
        }
        if !self.after.is_empty() {
            edits.push((self.at.at_end(), self.after));
        }
    }

    fn combine(&mut self, action: Action) -> Combined {
        if action.is_empty() {
            return Ok(());
        }
        if action.at == self.at {
            self.merge(action)
        } else {
            self.place(action)
        }
    }

    fn merge(&mut self, action: Action) -> Combined {
        if let (Some(ours), Some(theirs)) = (&self.replacement, &action.replacement)
            && ours != theirs
        {
            let at = self.at;
            return Err(format!(
                "{at:?} is replaced with both {ours:?} and {theirs:?}"
            ));
        }
        self.before.insert_str(0, &action.before);
        self.after.push_str(&action.after);
        self.replacement = action.replacement.or(self.replacement.take());
        self.swallow()?;
        self.place_all(action.children)
    }

    fn place_all(&mut self, actions: Vec<Action>) -> Combined {
        actions
            .into_iter()
            .try_for_each(|action| self.place(action))
    }

    /// Replacing a range takes the deletions inside it along.
    fn swallow(&mut self) -> Combined {
        if self.replacement.is_none() {
            return Ok(());
        }
        if let Some(child) = self.children.iter().find(|child| child.inserts()) {
            return Err(format!(
                "an edit at {:?} is lost in one at {:?}",
                child.at, self.at
            ));
        }
        self.children.clear();
        Ok(())
    }

    /// Adds an action on another range, inside this one.
    fn place(&mut self, mut action: Action) -> Combined {
        if self.children.is_empty() {
            // Most fixes are one edit.
            self.children.reserve_exact(1);
            self.children.push(action);
            return self.swallow();
        }
        let at = action.at;
        let children = &self.children;
        // An empty range touches what ends or starts at it without being inside.
        let left = children.partition_point(|child| child.at.end <= at.start);
        let from = left.saturating_sub(1);
        let right = from + children[from..].partition_point(|child| child.at.start < at.end);

        if right < left {
            // An insertion point in the middle of one child.
            self.children[left - 1].combine(action)?;
            return self.swallow();
        }
        if right == left {
            self.children.insert(left, action);
            return self.swallow();
        }
        let (first, last) = (children[left].at, children[right - 1].at);
        if right - left == 1 && first.contains(at) {
            self.children[left].combine(action)?;
            return self.swallow();
        }

        let mut inside: Vec<Action> = self.children.drain(left..right).collect();
        let crosses = |child: &Action| !at.contains(child.at);
        if !crosses(&inside[0]) && !inside.last().is_some_and(crosses) {
            let own = std::mem::replace(&mut action.children, inside);
            action.swallow()?;
            action.place_all(own)?;
            self.children.insert(left, action);
            return self.swallow();
        }
        // Deletions that overlap become one.
        let mut crossing = inside.iter().filter(|child| crosses(child));
        if let Some(child) = crossing.find(|child| action.inserts() || child.inserts()) {
            return Err(format!("edits at {:?} and {at:?} overlap", child.at));
        }
        inside.retain(|child| !crosses(child));
        self.children.splice(left..left, inside);
        action.at = at.join(first).join(last);
        self.combine(action)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn fix(source: &str, edit: impl FnOnce(&mut Fixer)) -> String {
        let mut fixer = Fixer::new(source.len() as u32);
        edit(&mut fixer);
        fixer.apply(source)
    }

    fn at(start: u32, end: u32) -> Span {
        Span::new(start, end)
    }

    /// Random edits, and what RuboCop's corrector made of them: see
    /// `script/correct/merges.rb`. `MERGES` names a longer recording.
    #[test]
    fn fixes_combine_as_in_rubocop() {
        let recorded = match std::env::var("MERGES") {
            Ok(path) => std::fs::read_to_string(path).unwrap(),
            Err(_) => include_str!("../../tests/correct/merges.jsonl").into(),
        };
        let span = |edit: &Value| {
            let offset = |i: usize| edit[i].as_u64().unwrap() as u32;
            at(offset(0), offset(1))
        };
        for line in recorded.lines() {
            let case: Value = serde_json::from_str(line).unwrap();
            let source = case["source"].as_str().unwrap();
            let mut all = Fixer::new(source.len() as u32);
            let (mut sound, mut merged) = (Vec::new(), Vec::new());
            for edits in case["fixes"].as_array().unwrap() {
                let mut fixer = Fixer::new(source.len() as u32);
                fixer.is_trial = true;
                for edit in edits.as_array().unwrap() {
                    match edit[3].as_str() {
                        Some(text) => fixer.replace(span(edit), text),
                        None => {
                            let text = |i: usize| edit[i].as_str().unwrap();
                            fixer.wrap(span(edit), text(2), text(4));
                        }
                    }
                }
                sound.push(!fixer.conflict);
                let mut with = all.clone();
                let fits = !fixer.conflict && with.absorb(fixer).is_ok();
                if fits {
                    all = with;
                }
                merged.push(fits);
            }
            assert_eq!(json!(sound), case["sound"], "{line}");
            assert_eq!(json!(merged), case["merged"], "{line}");
            let edits = all.clone().into_edits();
            let edits: Vec<Value> = edits
                .into_iter()
                .map(|(at, text)| json!([at.start, at.end, text]))
                .collect();
            assert_eq!(json!(edits), case["edits"], "{line}");
            assert_eq!(all.apply(source), case["result"], "{line}");
        }
    }

    #[test]
    fn insertions_at_one_range_nest() {
        let fixed = fix("abc", |fixer| {
            fixer.wrap(at(1, 2), "(", ")");
            fixer.wrap(at(1, 2), "[", "]");
            fixer.replace(at(1, 2), "B");
        });
        assert_eq!(fixed, "a[(B)]c");
    }

    #[test]
    fn a_wider_range_goes_outside() {
        let fixed = fix("abc", |fixer| {
            fixer.insert_before(at(1, 2), "1");
            fixer.insert_before(at(1, 3), "2");
            fixer.insert_after(at(0, 1), "3");
        });
        assert_eq!(fixed, "a321bc");
    }

    #[test]
    fn an_insertion_at_either_end_survives_replacing_everything() {
        let fixed = fix("abc", |fixer| {
            fixer.replace(at(0, 3), "x");
            fixer.insert_before(at(0, 0), "1");
            fixer.insert_after(at(3, 3), "2");
        });
        assert_eq!(fixed, "1x2");
    }

    #[test]
    fn overlapping_deletions_become_one() {
        let mut fixer = Fixer::new(6);
        fixer.remove(at(0, 3));
        fixer.remove(at(4, 5));
        fixer.remove(at(2, 5));
        assert_eq!(fixer.into_edits(), [(at(0, 5), String::new())]);
    }

    #[test]
    fn a_replacement_takes_deletions_inside_it_along() {
        let fixed = fix("abcdef", |fixer| {
            fixer.remove(at(2, 3));
            fixer.replace(at(1, 4), "X");
        });
        assert_eq!(fixed, "aXef");
    }

    #[test]
    #[should_panic(expected = "replaced with both")]
    fn two_replacements_conflict() {
        fix("abc", |fixer| {
            fixer.replace(at(0, 1), "x");
            fixer.replace(at(0, 1), "y");
        });
    }

    #[test]
    fn a_trial_reports_a_conflict() {
        let edited = Fixer::trial("abc", |fixer| {
            fixer.replace(at(0, 1), "x");
            fixer.replace(at(0, 1), "y");
            fixer.remove(at(2, 3));
        });
        assert_eq!(edited, None);
    }

    #[test]
    #[should_panic(expected = "is lost in")]
    fn an_insertion_inside_a_replacement_is_lost() {
        fix("abcd", |fixer| {
            fixer.insert_before(at(1, 2), "x");
            fixer.replace(at(0, 3), "y");
        });
    }

    #[test]
    #[should_panic(expected = "overlap")]
    fn a_replacement_and_a_deletion_cannot_cross() {
        fix("abcd", |fixer| {
            fixer.replace(at(0, 2), "x");
            fixer.remove(at(1, 3));
        });
    }
}
