//! Spans around other spans: RuboCop's `RangeHelp`.
//!
//! `range_between` is `Span::new`. `range_with_comments` needs to know which
//! comments belong to a node, and isn't here yet.

use super::util::{begins_its_line, is_space};
use crate::plugin::{Cx, Node, Part, Span};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Side {
    #[default]
    Both,
    Left,
    Right,
}

impl Side {
    fn has_left(self) -> bool {
        self != Side::Right
    }

    fn has_right(self) -> bool {
        self != Side::Left
    }
}

/// What `with_surrounding_space` takes along, in this order: spaces and tabs,
/// escaped newlines, newlines, whitespace of any kind.
#[derive(Clone, Copy, Debug)]
pub struct Space {
    pub side: Side,
    pub newlines: bool,
    pub whitespace: bool,
    pub continuations: bool,
}

/// From the name of the method that `call` calls to where `last` ends.
pub fn from_selector(call: Node<'_>, last: impl Into<Span>) -> Option<Span> {
    Some(Span::new(call.selector()?.start, last.into().end))
}

/// RuboCop's defaults.
impl Default for Space {
    fn default() -> Self {
        Self {
            side: Side::Both,
            newlines: true,
            whitespace: false,
            continuations: false,
        }
    }
}

pub fn with_surrounding_space(cx: &Cx<'_>, at: impl Into<Span>, space: Space) -> Span {
    let at = at.into();
    let (before, after) = around(cx, at);
    let blank = |c| matches!(c, ' ' | '\t');
    let mut span = at;
    if space.side.has_left() {
        let mut rest = before.trim_end_matches(blank);
        if space.continuations {
            rest = rest.trim_end_matches("\\\n");
        }
        if space.newlines {
            rest = rest.trim_end_matches('\n');
        }
        if space.whitespace {
            rest = rest.trim_end_matches(is_space);
        }
        span.start = rest.len() as u32;
    }
    if space.side.has_right() {
        let mut rest = after.trim_start_matches(blank);
        if space.continuations {
            rest = rest.trim_start_matches("\\\n");
        }
        if space.newlines {
            rest = rest.trim_start_matches('\n');
        }
        if space.whitespace {
            rest = rest.trim_start_matches(is_space);
        }
        span.end = at.end + (after.len() - rest.len()) as u32;
    }
    span
}

pub fn with_surrounding_comma(cx: &Cx<'_>, at: impl Into<Span>, side: Side) -> Span {
    let at = at.into();
    let (before, after) = around(cx, at);
    let commas = |text: &str, rest: &str| (text.len() - rest.len()) as u32;
    let mut span = at;
    if side.has_left() {
        span.start -= commas(before, before.trim_end_matches(','));
    }
    if side.has_right() {
        span.end += commas(after, after.trim_start_matches(','));
    }
    span
}

fn around<'a>(cx: &Cx<'a>, at: Span) -> (&'a str, &'a str) {
    let text = cx.source().text();
    (&text[..at.start as usize], &text[at.end as usize..])
}

/// From the start of its first line to the end of its last one.
pub fn by_whole_lines(cx: &Cx<'_>, at: impl Into<Span>) -> Span {
    let at = at.into();
    let source = cx.source();
    let first = source.line_span(source.line(at.start));
    first.to(source.line_span(source.line(at.end)))
}

/// The same with the newline that ends it, if there is one.
pub fn by_whole_lines_with_newline(cx: &Cx<'_>, at: impl Into<Span>) -> Span {
    let lines = by_whole_lines(cx, at);
    let end = (lines.end + 1).min(cx.source().text().len() as u32);
    Span::new(lines.start, end)
}

/// From the column where the node starts to the one where it ends, both on its first line:
/// where `source_range(buffer, line, column...last_column)` is.
pub fn columns_on_first_line(cx: &Cx<'_>, node: Node<'_>) -> Span {
    let Span { start, end } = node.span();
    if node.is_single_line() {
        return node.span();
    }
    let size = i64::from(cx.column(end)) - i64::from(cx.column(start));
    Span::new(start, offset_by(cx, start, size.max(0)))
}

/// What to remove with a statement: its whole lines, with a comment after it
/// and the newline, when no other code is on them. Otherwise the statement and
/// the spaces after it.
pub fn for_statement_removal(cx: &Cx<'_>, at: impl Into<Span>) -> Span {
    let at = at.into();
    let line = cx.source().line_span(cx.line(at.end));
    let rest = cx.text(Span::new(at.end, line.end));
    let rest = rest.trim_start_matches(is_space);
    if begins_its_line(cx, at) && (rest.is_empty() || rest.starts_with('#')) {
        return by_whole_lines_with_newline(cx, at);
    }
    let space = Space {
        side: Side::Right,
        newlines: false,
        ..Space::default()
    };
    with_surrounding_space(cx, at, space)
}

/// What is between a literal's delimiters.
pub fn contents(node: Node<'_>) -> Option<Span> {
    let (begin, end) = (node.loc(Part::Begin)?, node.loc(Part::End)?);
    Some(Span::new(begin.end, end.start))
}

/// From the first argument, or parameter, to the last.
pub fn arguments(node: Node<'_>) -> Option<Span> {
    let (first, last) = (node.first_argument()?, node.last_argument()?);
    Some(first.span().join(last.span()))
}

/// The column where an editor shows it: a byte order mark is not counted, so the mark
/// itself, where the first line starts, is at -1.
pub fn effective_column(cx: &Cx<'_>, at: impl Into<Span>) -> i64 {
    let start = at.into().start;
    let has_mark = cx.source().text().starts_with('\u{feff}') && cx.line(start) == 1;
    i64::from(cx.column(start)) - i64::from(has_mark)
}

/// How far `base` is to the right of `at`.
pub fn column_offset_between(cx: &Cx<'_>, base: impl Into<Span>, at: impl Into<Span>) -> i64 {
    effective_column(cx, base) - effective_column(cx, at)
}

/// Moves an offset by characters, as far as the file goes.
pub fn offset_by(cx: &Cx<'_>, at: u32, chars: i64) -> u32 {
    let (before, after) = cx.source().text().split_at(at as usize);
    let count = chars.unsigned_abs() as usize;
    if chars < 0 {
        let mut starts = before.char_indices().rev().map(|(start, _)| start);
        return count
            .checked_sub(1)
            .map_or(at, |n| starts.nth(n).unwrap_or(0) as u32);
    }
    let size: usize = after.chars().take(count).map(char::len_utf8).sum();
    at + size as u32
}

/// Like `offset_by`, and past the end of the file one byte for each character, as a range
/// of RuboCop's may go.
pub fn offset_beyond(cx: &Cx<'_>, at: u32, chars: i64) -> u32 {
    let offset = offset_by(cx, at, chars);
    let there = cx.source().chars(Span::new(at.min(offset), at.max(offset)));
    offset + (chars - i64::from(there)).max(0) as u32
}
