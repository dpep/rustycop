//! Extra space that lines code up with the lines around it: RuboCop's
//! `PrecedingFollowingAlignment`. A cop that uses it says `tokens()` in `interests`.

use super::util::{begins_its_line, is_space};
use crate::plugin::{Cx, Kind, Part, Span, Token, TokenKind};
use std::rc::Rc;

/// The range is lined up with the start of a word, the same code, or an operator that
/// ends in `=`, on a line near it.
pub fn is_aligned_with_something(cx: &mut Cx<'_>, at: Span) -> bool {
    let (edge, code) = (cx.column(at.start) as usize, cx.text(at));
    let starts_word = |line: &str| {
        let before = edge.checked_sub(1).and_then(|from| chars(line, from, 2));
        before.is_some_and(|pair| {
            let mut pair = pair.chars();
            pair.next().is_some_and(is_space) && pair.next().is_some_and(|c| !is_space(c))
        })
    };
    let length = code.chars().count();
    is_aligned(cx, at, |line| {
        starts_word(line) || chars(line, edge, length) == Some(code)
    })
}

/// The same for an operator, which the start of a word doesn't count for.
pub fn is_aligned_with_operator(cx: &mut Cx<'_>, at: Span) -> bool {
    let (edge, code) = (cx.column(at.start) as usize, cx.text(at));
    let length = code.chars().count();
    is_aligned(cx, at, |line| chars(line, edge, length) == Some(code))
}

/// How an assignment stands to the next one in its group, which is made of assignments
/// at one indentation without a blank line between them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlignedEquals {
    Yes,
    No,
    /// There is no other one.
    Alone,
}

pub fn aligned_with_preceding_equals_operator(cx: &mut Cx<'_>, at: Span) -> AlignedEquals {
    let line = cx.line(at.start);
    aligned_with_equals_sign(cx, at, (1..=line).rev())
}

pub fn aligned_with_subsequent_equals_operator(cx: &mut Cx<'_>, at: Span) -> AlignedEquals {
    let line = cx.line(at.start);
    let last = operators(cx).lines.len() as u32;
    aligned_with_equals_sign(cx, at, line..=last)
}

/// What a file has on its lines, by line less one.
#[derive(Default)]
struct Operators {
    lines: Vec<OnLine>,
}

#[derive(Clone, Copy, Default)]
struct OnLine {
    /// The first operator that others can be lined up with.
    operator: Option<Token>,
    /// It assigns, and not as a part of a method definition.
    is_assignment: bool,
    /// The line has nothing but a comment.
    is_comment: bool,
}

fn operators<'a>(cx: &mut Cx<'a>) -> Rc<Operators> {
    if let Some(known) = cx.state::<Option<Rc<Operators>>>() {
        return known.clone();
    }
    let mut lines = vec![OnLine::default(); cx.source().lines().count()];
    let mut after_colon = false;
    for &token in cx.tokens() {
        let is_symbol = std::mem::replace(&mut after_colon, token.kind == TokenKind::SymbolBegin);
        if is_symbol || !is_equals_operator(token, cx) {
            continue;
        }
        if let Some(line) = lines.get_mut(cx.line(token.span.start) as usize - 1)
            && line.operator.is_none()
        {
            line.operator = Some(token);
            line.is_assignment = is_equal_sign(token);
        }
    }
    for node in cx.root().into_iter().flat_map(|root| root.each_node()) {
        let part = match node.kind() {
            Kind::Optarg => Part::Operator,
            Kind::Def => Part::Assignment,
            _ => continue,
        };
        if let Some(sign) = node.loc(part)
            && let Some(line) = lines.get_mut(cx.line(sign.start) as usize - 1)
            && line.operator.is_some_and(|token| token.span == sign)
        {
            line.is_assignment = false;
        }
    }
    for comment in cx.comments() {
        if let Some(line) = lines.get_mut(comment.line as usize - 1)
            && begins_its_line(cx, *comment)
        {
            line.is_comment = true;
        }
    }
    let made = Rc::new(Operators { lines });
    *cx.state() = Some(made.clone());
    made
}

/// An operator that ends in `=`, or `<<`.
fn is_equals_operator(token: Token, cx: &Cx<'_>) -> bool {
    match token.kind {
        TokenKind::Operator => {
            matches!(cx.text(token), "==" | "===" | "!=" | "<=" | ">=" | "<<")
        }
        _ => is_equal_sign(token),
    }
}

fn is_equal_sign(token: Token) -> bool {
    matches!(token.kind, TokenKind::Equal | TokenKind::OpAssign)
}

/// Looks at the nearest line above and the nearest below, and then at the nearest ones
/// with the same indentation.
fn is_aligned(cx: &mut Cx<'_>, at: Span, matches: impl Fn(&str) -> bool) -> bool {
    let on = operators(cx);
    let cx = &*cx;
    let line = cx.line(at.start);
    let last = on.lines.len() as u32;
    let indentation = code_column(cx.line_text(line));
    let is_near = |lines: &mut dyn Iterator<Item = u32>, same_level: bool| {
        for line in lines {
            let text = cx.line_text(line);
            let Some(column) = code_column(text) else {
                continue;
            };
            if on.lines[line as usize - 1].is_comment {
                continue;
            }
            if same_level {
                // Deeper lines are inside the code, and what is less deep ends it.
                match Some(column).cmp(&indentation) {
                    std::cmp::Ordering::Less => return false,
                    std::cmp::Ordering::Greater => continue,
                    std::cmp::Ordering::Equal => {}
                }
            }
            return matches(text) || ends_with_operator(cx, &on, at, line);
        }
        false
    };
    [false, true].into_iter().any(|same_level| {
        is_near(&mut (1..line).rev(), same_level) || is_near(&mut (line + 1..=last), same_level)
    })
}

/// Both end in the same column.
fn ends_with_operator(cx: &Cx<'_>, on: &Operators, at: Span, line: u32) -> bool {
    let Some(other) = on.lines[line as usize - 1].operator else {
        return false;
    };
    let code = cx.text(at);
    let fits = code.ends_with('=') || code == "<<" && is_equal_sign(other);
    fits && cx.column(at.end) == cx.column(other.span.end)
}

fn aligned_with_equals_sign(
    cx: &mut Cx<'_>,
    at: Span,
    lines: impl Iterator<Item = u32>,
) -> AlignedEquals {
    let on = operators(cx);
    let cx = &*cx;
    let start = cx.line(at.start);
    let indentation = indentation_of(cx.line_text(start));
    let mut in_group = lines
        .scan(true, |was_at_level, line| {
            let text = cx.line_text(line);
            let is_blank = text.trim().is_empty();
            let own = indentation_of(text);
            let here = on.lines[line as usize - 1];
            let interrupts = line != start && here.operator.is_some() && !here.is_assignment;
            if interrupts || (own < indentation && !is_blank) || (*was_at_level && is_blank) {
                return None;
            }
            if !is_blank {
                *was_at_level = own == indentation;
            }
            Some((line, here.is_assignment && own == indentation))
        })
        .filter_map(|(line, counts)| counts.then_some(line));
    match in_group.nth(1) {
        None => AlignedEquals::Alone,
        Some(line) if ends_with_operator(cx, &on, at, line) => AlignedEquals::Yes,
        Some(_) => AlignedEquals::No,
    }
}

fn indentation_of(line: &str) -> usize {
    line.chars().take_while(|&c| is_space(c)).count()
}

/// Where a line's code starts.
fn code_column(line: &str) -> Option<usize> {
    line.chars().position(|c| !is_space(c))
}

/// Ruby's `line[from, length]`.
fn chars(line: &str, from: usize, length: usize) -> Option<&str> {
    let mut offsets = line.char_indices().map(|(at, _)| at).chain([line.len()]);
    let start = offsets.nth(from)?;
    let end = match length {
        0 => start,
        _ => offsets.nth(length - 1).unwrap_or(line.len()),
    };
    Some(&line[start..end])
}
