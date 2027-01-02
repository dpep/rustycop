//! Adapted from RuboCop's `style/directive_scope.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::range_help;
use crate::plugin::{
    Comment, Cop, CopDef, Cx, Directive, FileDirectives, Fixer, Interests, Mode, RubyRegex,
};
use std::collections::HashMap;

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/DirectiveScope", |_| Ok(DirectiveScope))
}

struct DirectiveScope;

impl Cop for DirectiveScope {
    fn interests(&self) -> Interests {
        Interests::new().directives()
    }

    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        let directives = cx.directives();
        let (ends, pops) = (&last_lines(directives), &balancing_pops(directives));
        for directive in directives.iter().filter(|d| d.comment.alone) {
            let scope = Scope {
                directive,
                directives,
                ends,
                pops,
            };
            match directive.mode {
                Mode::Disable => scope.check_disable(cx),
                Mode::Push if !directive.signed_names().is_empty() => scope.check_push(cx),
                Mode::Enable if !directive.is_for_all() => scope.check_enable(cx),
                _ => {}
            }
        }
    }
}

/// By where a directive's comment starts, the line where all that it switches off is on
/// again, if there is one.
type Ends = HashMap<u32, Option<u32>>;

fn last_lines(directives: FileDirectives<'_>) -> Ends {
    let mut ends = Ends::new();
    for lines in directives.disabled_lines() {
        if let Some(directive) = lines.directive {
            let end = ends.entry(directive.comment.span.start);
            let end = end.or_insert(lines.last);
            if *end != lines.last {
                *end = None;
            }
        }
    }
    ends
}

/// By where the comment of a `push` starts, the `pop` that belongs to it.
type Pops<'a> = HashMap<u32, &'a Directive>;

fn balancing_pops(directives: FileDirectives<'_>) -> Pops<'_> {
    let (mut pops, mut open) = (Pops::new(), Vec::new());
    for directive in directives.iter() {
        match directive.mode {
            Mode::Push => open.push(directive.comment.span.start),
            Mode::Pop => pops.extend(open.pop().map(|push| (push, directive))),
            _ => {}
        }
    }
    pops
}

/// A directive that may open a scope of one statement.
struct Scope<'a, 'e> {
    directive: &'a Directive,
    directives: FileDirectives<'a>,
    ends: &'e Ends,
    pops: &'e Pops<'a>,
}

impl<'a> Scope<'a, '_> {
    fn check_disable(&self, cx: &mut Cx<'a>) {
        let end = self.ends.get(&self.directive.comment.span.start);
        let Some(closing) = end
            .copied()
            .flatten()
            .and_then(|line| self.closing_at(line))
        else {
            return;
        };
        let enables = matches!(closing.mode, Mode::Enable | Mode::EnableNext);
        if !enables || !self.has_same_cops(closing) {
            return;
        }
        let word = &self.directive.word;
        let message = format!(
            "Use `{word}-next` instead of a `{word}`/`enable` pair around a single statement."
        );
        cx.offense_with_fix(self.directive.comment, message, |fixer, cx| {
            self.convert(closing, fixer, cx);
        });
    }

    fn check_push(&self, cx: &mut Cx<'a>) {
        let Some(pop) = self.pops.get(&self.directive.comment.span.start) else {
            return;
        };
        if !pop.comment.alone || self.closing_at(pop.comment.line).is_none() {
            return;
        }
        let names = self.directive.signed_names();
        let has = |sign| names.iter().any(|(known, _)| *known == sign);
        let list = || {
            let names: Vec<&str> = names.iter().map(|(_, name)| *name).collect();
            names.join(", ")
        };
        let (word, cops) = match (has('-'), has('+')) {
            (true, true) => ("next", self.directive.cops().to_owned()),
            (true, false) => ("disable-next", list()),
            _ => ("enable-next", list()),
        };
        let message = format!("Use `{word}` instead of `push`/`pop` around a single statement.");
        cx.offense_with_fix(self.directive.comment, message, |fixer, cx| {
            let reason = match &self.directive.reason {
                Some(reason) => format!(" -- {reason}"),
                None => String::new(),
            };
            let text = format!("# rubocop:{word} {cops}{reason}");
            fixer.replace(self.directive.comment, text);
            remove_line(pop.comment, fixer, cx);
        });
    }

    /// An `enable` inside a disabled region, and the `disable` that goes on with it.
    fn check_enable(&self, cx: &mut Cx<'a>) {
        let Some((first, last)) = self.directives.statement_after(&self.directive.comment) else {
            return;
        };
        let line = self.directive.comment.line;
        let closing = self.at_line(last + 1).filter(|closing| {
            first == line + 1
                && closing.comment.alone
                && closing.mode == Mode::Disable
                && self.has_same_cops(closing)
                && self.interrupts_disabled_lines(closing)
        });
        let Some(closing) = closing else { return };
        let message =
            "Use `enable-next` instead of an `enable`/`disable` pair around a single statement.";
        cx.offense_with_fix(self.directive.comment, message, |fixer, cx| {
            self.convert(closing, fixer, cx);
        });
    }

    fn convert(&self, closing: &Directive, fixer: &mut Fixer, cx: &Cx<'_>) {
        let word = &self.directive.word;
        let text = cx.text(self.directive.comment);
        let pattern = RubyRegex::new(&format!(r"\b{word}\b"));
        if let Some((start, end)) = pattern.ok().and_then(|pattern| pattern.find(text)) {
            let text = format!("{}{word}-next{}", &text[..start], &text[end..]);
            fixer.replace(self.directive.comment, text);
        }
        remove_line(closing.comment, fixer, cx);
    }

    fn has_same_cops(&self, other: &Directive) -> bool {
        let sorted = |directive: &Directive| {
            let mut names = directive.raw_names();
            names.sort_unstable();
            names.join(",")
        };
        sorted(self.directive) == sorted(other)
    }

    fn at_line(&self, line: u32) -> Option<&'a Directive> {
        // They are in order.
        let all = self.directives.iter().as_slice();
        let at = all.partition_point(|directive| directive.comment.line < line);
        all.get(at)
            .filter(|directive| directive.comment.line == line)
    }

    /// The directive on this line, if the one statement between it and ours is all there
    /// is between them.
    fn closing_at(&self, line: u32) -> Option<&'a Directive> {
        let closing = self.at_line(line)?;
        let (first, last) = self.directives.statement_after(&self.directive.comment)?;
        let is_only = first == self.directive.comment.line + 1 && last + 1 == line;
        is_only.then_some(closing)
    }

    /// `closed_open_disables?`, for each cop that we name.
    fn interrupts_disabled_lines(&self, closing: &Directive) -> bool {
        let line = self.directive.comment.line;
        self.directives.cops_of(self.directive).iter().all(|name| {
            let name = self.directives.qualify(name.trim(), false);
            let lines = || {
                self.directives
                    .disabled_lines_of(name.as_deref().unwrap_or_default())
            };
            let is_closing = |by: &Directive| by.comment == closing.comment;
            lines().any(|lines| lines.last == Some(line))
                && lines().any(|lines| lines.directive.is_some_and(is_closing))
        })
    }
}

fn remove_line(comment: Comment, fixer: &mut Fixer, cx: &Cx<'_>) {
    fixer.remove(range_help::by_whole_lines_with_newline(cx, comment));
}
