//! Adapted from RuboCop's `style/redundant_line_continuation.rb` (MIT, Copyright (c)
//! Bozhidar Batsov).

use crate::cops::support::reparsed_equivalence::verified_places;
use crate::cops::support::source_lines::is_blank;
use crate::cops::support::util::is_space;
use crate::plugin::{Cop, CopDef, Cx, Interests, Span, TokenKind};

const MESSAGE: &str = "Redundant line continuation.";

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/RedundantLineContinuation", |config| {
        Ok(RedundantLineContinuation {
            old_parser: config.target_ruby() < (3, 3),
        })
    })
}

struct RedundantLineContinuation {
    old_parser: bool,
}

impl Cop for RedundantLineContinuation {
    fn interests(&self) -> Interests {
        Interests::new().tokens()
    }

    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        let Some(root) = cx.root() else { return };
        let code = root.span();
        let found = memchr::memmem::find_iter(root.source().as_bytes(), b"\\\n");
        let found = found.map(|at| Span::new(code.start + at as u32, code.start + at as u32 + 2));
        if self.old_parser && found.clone().any(|at| is_above_space_in_chain(at, cx)) {
            return cx.hand_over("a chain across a line of spaces");
        }
        let found: Vec<Span> = found.filter(|at| may_be_redundant(*at, cx)).collect();
        for at in verified_places(cx, &found, |fixer, at| fixer.remove_leading(at, 1)) {
            cx.offense_with_fix(at, MESSAGE, |fixer, _| fixer.remove_leading(at, 1));
        }

        // After the last statement, which the root doesn't include.
        let bytes = cx.source().text().as_bytes();
        let rest = &bytes[code.end as usize..];
        let end = code.end as usize + memchr::memchr(b'\n', rest).unwrap_or(rest.len());
        if !bytes[..end].ends_with(b"\\") {
            return;
        }
        let at = Span::new(end as u32 - 1, end as u32);
        let is_redundant = !is_in_comment(at, cx)
            && !verified_places(cx, &[at], |fixer, at| fixer.remove_leading(at, 1)).is_empty();
        if is_redundant {
            cx.offense_with_fix(at, MESSAGE, |fixer, _| fixer.remove_trailing(at, 1));
        }
    }
}

/// Whether only the parser can tell.
fn may_be_redundant(at: Span, cx: &Cx<'_>) -> bool {
    !is_in_comment(at, cx)
        && !is_between_strings(at, cx)
        && !is_in_string(at, cx)
        && !is_above_gap_in_chain(at, cx)
}

fn is_in_comment(at: Span, cx: &Cx<'_>) -> bool {
    let comments = cx.comments();
    let before = comments.partition_point(|comment| comment.span.start < at.end);
    before > 0 && comments[before - 1].span.overlaps(at)
}

fn is_in_string(at: Span, cx: &Cx<'_>) -> bool {
    let tokens = cx.tokens();
    let before = tokens.partition_point(|token| token.span.start < at.end);
    let mut content = tokens[..before].iter().rev();
    content.any(|token| token.kind == TokenKind::StringContent && token.span.overlaps(at))
}

/// It joins two strings: `"a" \` and `"b"` below.
fn is_between_strings(at: Span, cx: &Cx<'_>) -> bool {
    use TokenKind::{HeredocBegin, HeredocEnd, StringBegin, StringEnd};
    let tokens = cx.tokens();
    let line = cx.line(at.start);
    let after = tokens.partition_point(|token| token.span.end <= at.start);
    let before = after.checked_sub(1).map(|before| tokens[before]);
    let after = tokens[after..]
        .iter()
        .find(|token| token.span.start >= at.end);
    let ends_one = before.is_some_and(|before| {
        matches!(before.kind, StringEnd | HeredocEnd) && cx.line(before.span.end) == line
    });
    let starts_one = after.is_some_and(|after| {
        matches!(after.kind, StringBegin | HeredocBegin) && cx.line(after.span.start) == line + 1
    });
    ends_one && starts_one
}

/// The older parser allows a chain to go on below this, unlike one below an empty line.
fn is_above_space_in_chain(at: Span, cx: &Cx<'_>) -> bool {
    let text = cx.source().text();
    let code = text[at.end as usize..].trim_start_matches(is_space);
    let space = &text[at.end as usize..text.len() - code.len()];
    space.contains('\n') && (code.starts_with('.') || code.starts_with("&."))
}

/// A chain goes on below a blank line, which takes the backslash.
fn is_above_gap_in_chain(at: Span, cx: &Cx<'_>) -> bool {
    let line = cx.line(at.start);
    let code = cx.line_text(line).trim_start_matches(is_space);
    (code.starts_with('.') || code.starts_with("&.")) && is_blank(cx.line_text(line + 1))
}
