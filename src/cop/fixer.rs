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
            root: Action::new(Span::new(0, u32::MAX)),
        }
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

    pub fn is_empty(&self) -> bool {
        self.root.is_empty()
    }

    /// The edits in the order RuboCop lists them: an insertion on either side
    /// of a replacement is an edit of its own.
    pub fn edits(&self) -> Vec<(Span, &str)> {
        let mut edits = Vec::new();
        self.root.edits(&mut edits);
        edits
    }

    /// The source with the edits made.
    pub fn apply(&self, source: &str) -> String {
        let mut out = String::with_capacity(source.len());
        let mut done = 0;
        for (at, text) in self.edits() {
            out.push_str(&source[done..at.start as usize]);
            out.push_str(text);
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
        self.root.combine(action);
    }
}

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

    fn edits<'a>(&'a self, edits: &mut Vec<(Span, &'a str)>) {
        if !self.before.is_empty() {
            edits.push((self.at.at_start(), &self.before));
        }
        if let Some(text) = &self.replacement {
            edits.push((self.at, text));
        }
        for child in &self.children {
            child.edits(edits);
        }
        if !self.after.is_empty() {
            edits.push((self.at.at_end(), &self.after));
        }
    }

    #[track_caller]
    fn combine(&mut self, action: Action) {
        if action.is_empty() {
            return;
        }
        if action.at == self.at {
            self.merge(action);
        } else {
            self.place(action);
        }
    }

    #[track_caller]
    fn merge(&mut self, action: Action) {
        if let (Some(ours), Some(theirs)) = (&self.replacement, &action.replacement) {
            assert!(
                ours == theirs,
                "{:?} is replaced with both {ours:?} and {theirs:?}",
                self.at
            );
        }
        self.before.insert_str(0, &action.before);
        self.after.push_str(&action.after);
        self.replacement = action.replacement.or(self.replacement.take());
        self.swallow();
        for child in action.children {
            self.place(child);
        }
    }

    /// Replacing a range takes the deletions inside it along.
    #[track_caller]
    fn swallow(&mut self) {
        if self.replacement.is_none() {
            return;
        }
        if let Some(child) = self.children.iter().find(|child| child.inserts()) {
            panic!("an edit at {:?} is lost in one at {:?}", child.at, self.at);
        }
        self.children.clear();
    }

    /// Adds an action on another range, inside this one.
    #[track_caller]
    fn place(&mut self, mut action: Action) {
        let at = action.at;
        let children = &self.children;
        // An empty range touches what ends or starts at it without being inside.
        let left = children.partition_point(|child| child.at.end <= at.start);
        let from = left.saturating_sub(1);
        let right = from + children[from..].partition_point(|child| child.at.start < at.end);

        if right < left {
            // An insertion point in the middle of one child.
            self.children[left - 1].combine(action);
            self.swallow();
            return;
        }
        if right == left {
            self.children.insert(left, action);
            self.swallow();
            return;
        }
        let (first, last) = (children[left].at, children[right - 1].at);
        if right - left == 1 && first.contains(at) {
            self.children[left].combine(action);
            self.swallow();
            return;
        }

        let mut inside: Vec<Action> = self.children.drain(left..right).collect();
        let crosses = |child: &Action| !at.contains(child.at);
        if !crosses(&inside[0]) && !inside.last().is_some_and(crosses) {
            action.children = inside;
            action.swallow();
            self.children.insert(left, action);
            self.swallow();
            return;
        }
        // Deletions that overlap become one.
        for child in inside.iter().filter(|child| crosses(child)) {
            assert!(
                !action.inserts() && !child.inserts(),
                "edits at {:?} and {at:?} overlap",
                child.at
            );
        }
        inside.retain(|child| !crosses(child));
        self.children.splice(left..left, inside);
        action.at = at.join(first).join(last);
        self.combine(action);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fix(source: &str, edit: impl FnOnce(&mut Fixer)) -> String {
        let mut fixer = Fixer::new(source.len() as u32);
        edit(&mut fixer);
        fixer.apply(source)
    }

    fn at(start: u32, end: u32) -> Span {
        Span::new(start, end)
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
        assert_eq!(fixer.edits(), [(at(0, 5), "")]);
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
