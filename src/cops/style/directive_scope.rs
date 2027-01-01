//! Adapted from RuboCop's `style/directive_scope.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::range_help;
use crate::plugin::{
    Comment, Cop, CopDef, Cx, Directive, FileDirectives, Fixer, Interests, Mode, RubyRegex,
};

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
        for directive in directives.iter().filter(|d| d.comment.own_line) {
            let scope = Scope {
                directive,
                directives,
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

/// A directive that may open a scope of one statement.
struct Scope<'a> {
    directive: &'a Directive,
    directives: FileDirectives<'a>,
}

impl<'a> Scope<'a> {
    fn check_disable(&self, cx: &mut Cx<'a>) {
        let Some(closing) = self.last_line().and_then(|line| self.closing_at(line)) else {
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
        let Some(pop) = self.balancing_pop() else {
            return;
        };
        if !pop.comment.own_line || self.closing_at(pop.comment.line).is_none() {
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
                && closing.comment.own_line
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
        self.directives.iter().find(|d| d.comment.line == line)
    }

    /// The directive on this line, if the one statement between it and ours is all there
    /// is between them.
    fn closing_at(&self, line: u32) -> Option<&'a Directive> {
        let closing = self.at_line(line)?;
        let (first, last) = self.directives.statement_after(&self.directive.comment)?;
        let is_only = first == self.directive.comment.line + 1 && last + 1 == line;
        is_only.then_some(closing)
    }

    /// The line where all that our directive switches off is on again.
    fn last_line(&self) -> Option<u32> {
        let lines = self.directives.disabled_lines();
        let mut ends = lines
            .filter(|lines| lines.directive.is_some_and(|d| self.is(d)))
            .map(|lines| lines.last);
        let end = ends.next()?;
        end.filter(|_| ends.all(|other| other == end))
    }

    fn is(&self, other: &Directive) -> bool {
        self.directive.comment == other.comment
    }

    fn balancing_pop(&self) -> Option<&'a Directive> {
        let mut depth = 0;
        let line = self.directive.comment.line;
        for directive in self.directives.iter().filter(|d| d.comment.line > line) {
            match directive.mode {
                Mode::Push => depth += 1,
                Mode::Pop if depth == 0 => return Some(directive),
                Mode::Pop => depth -= 1,
                _ => {}
            }
        }
        None
    }

    /// `closed_open_disables?`, for each cop that we name.
    fn interrupts_disabled_lines(&self, closing: &Directive) -> bool {
        let line = self.directive.comment.line;
        self.directives.cops_of(self.directive).iter().all(|name| {
            let name = self.directives.qualify(name.trim(), false);
            let lines = || {
                let lines = self.directives.disabled_lines();
                lines.filter(|lines| Some(lines.cop) == name.as_deref())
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
