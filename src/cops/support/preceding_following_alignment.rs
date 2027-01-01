//! Extra space that lines code up with the lines around it: RuboCop's
//! `PrecedingFollowingAlignment`. A cop that uses it says `tokens()` in `interests`.

use super::parser_tokens::last_token_start;
use super::util::is_space;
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
    let last = cx.source().code_line_count();
    aligned_with_equals_sign(cx, at, line..=last)
}

/// The assignments in the group of this one, as `aligned_with_preceding_equals_operator`
/// and the other see it, by line: `all_relevant_assignment_lines`.
pub fn assignments_in_group(cx: &mut Cx<'_>, at: Span) -> Vec<Token> {
    let (on, assigns) = (operators(cx), assignments(cx));
    let cx = &*cx;
    let line = cx.line(at.start);
    let last = cx.source().code_line_count();
    let above = assignment_lines(cx, &on, &assigns, (1..=line).rev());
    let below = assignment_lines(cx, &on, &assigns, line..=last);
    let mut lines: Vec<u32> = above.chain(below).collect();
    lines.sort_unstable();
    lines.dedup();
    lines.into_iter().filter_map(|line| on.on(line)).collect()
}

/// The sign is one that `assignments_in_group` may have.
pub fn is_assignment_to_align(cx: &mut Cx<'_>, sign: Token) -> bool {
    let (on, assigns) = (operators(cx), assignments(cx));
    let line = cx.line(sign.span.start);
    on.on(line) == Some(sign) && assigns.0[line as usize - 1]
}

/// The line has nothing but a comment.
pub fn is_comment_line(cx: &Cx<'_>, line: u32) -> bool {
    cx.comment_on_line(line)
        .is_some_and(|comment| comment.own_line)
}

/// Operators that others can be lined up with.
#[derive(Default)]
struct Operators {
    /// The first on each line, by line less one.
    by_line: Vec<Option<Token>>,
    /// The line of the last token.
    last_line: u32,
}

impl Operators {
    fn on(&self, line: u32) -> Option<Token> {
        self.by_line[line as usize - 1]
    }

    /// `tokens_within(line)`, which has all tokens when none start on the line or after it.
    fn within(&self, line: u32) -> Option<Token> {
        if line > self.last_line {
            return self.by_line.iter().copied().flatten().next();
        }
        self.on(line)
    }
}

fn operators<'a>(cx: &mut Cx<'a>) -> Rc<Operators> {
    if let Some(known) = cx.state::<Option<Rc<Operators>>>() {
        return known.clone();
    }
    let mut lines = vec![None; cx.source().code_line_count() as usize];
    let tokens = cx.tokens();
    for kind in [TokenKind::Equal, TokenKind::OpAssign, TokenKind::Operator] {
        for place in cx.token_places(kind) {
            let token = tokens[place];
            let is_symbol = place > 0 && tokens[place - 1].kind == TokenKind::SymbolBegin;
            if is_symbol || !is_equals_operator(token, cx) {
                continue;
            }
            if let Some(line) = lines.get_mut(cx.line(token.span.start) as usize - 1)
                && line.is_none_or(|first: Token| token.span.start < first.span.start)
            {
                *line = Some(token);
            }
        }
    }
    let made = Rc::new(Operators {
        by_line: lines,
        last_line: last_token_start(tokens, cx).map_or(0, |start| cx.line(start)),
    });
    *cx.state() = Some(made.clone());
    made
}

/// Whether the first operator of each line assigns, and not as a part of a method
/// definition.
struct Assignments(Vec<bool>);

fn assignments<'a>(cx: &mut Cx<'a>) -> Rc<Assignments> {
    if let Some(known) = cx.state::<Option<Rc<Assignments>>>() {
        return known.clone();
    }
    let on = operators(cx);
    let assigns = |operator: &Option<Token>| operator.is_some_and(is_equal_sign);
    let mut lines: Vec<bool> = on.by_line.iter().map(assigns).collect();
    for node in cx.root().into_iter().flat_map(|root| root.each_node()) {
        let part = match node.kind() {
            Kind::Optarg => Part::Operator,
            Kind::Def => Part::Assignment,
            _ => continue,
        };
        if let Some(sign) = node.loc(part) {
            let line = cx.line(sign.start);
            if on.on(line).is_some_and(|token| token.span == sign) {
                lines[line as usize - 1] = false;
            }
        }
    }
    let made = Rc::new(Assignments(lines));
    *cx.state() = Some(made.clone());
    made
}

/// An operator that ends in `=`, or `<<`.
pub fn is_equals_operator(token: Token, cx: &Cx<'_>) -> bool {
    match token.kind {
        TokenKind::Operator => {
            matches!(cx.text(token), "==" | "===" | "!=" | "<=" | ">=" | "<<")
        }
        _ => is_equal_sign(token),
    }
}

pub fn is_equal_sign(token: Token) -> bool {
    matches!(token.kind, TokenKind::Equal | TokenKind::OpAssign)
}

/// Looks at the nearest line above and the nearest below, and then at the nearest ones
/// with the same indentation.
fn is_aligned(cx: &mut Cx<'_>, at: Span, matches: impl Fn(&str) -> bool) -> bool {
    // Only these can end where an operator does.
    let ends_as_operator = cx.text(at).ends_with('=') || cx.text(at) == "<<";
    let on = ends_as_operator.then(|| operators(cx));
    let cx = &*cx;
    let line = cx.line(at.start);
    let last = cx.source().code_line_count();
    let indentation = code_column(cx.line_text(line));
    let is_near = |lines: &mut dyn Iterator<Item = u32>, same_level: bool| {
        for line in lines {
            let text = cx.line_text(line);
            let Some(column) = code_column(text) else {
                continue;
            };
            if is_comment_line(cx, line) {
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
            let ends_alike = |on: &Rc<Operators>| ends_with_operator(cx, on, at, line);
            return matches(text) || on.as_ref().is_some_and(ends_alike);
        }
        false
    };
    [false, true].into_iter().any(|same_level| {
        is_near(&mut (1..line).rev(), same_level) || is_near(&mut (line + 1..=last), same_level)
    })
}

/// Both end in the same column.
fn ends_with_operator(cx: &Cx<'_>, on: &Operators, at: Span, line: u32) -> bool {
    let Some(other) = on.within(line) else {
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
    let (on, assigns) = (operators(cx), assignments(cx));
    let cx = &*cx;
    let second = assignment_lines(cx, &on, &assigns, lines).nth(1);
    match second {
        None => AlignedEquals::Alone,
        Some(line) if ends_with_operator(cx, &on, at, line) => AlignedEquals::Yes,
        Some(_) => AlignedEquals::No,
    }
}

/// `relevant_assignment_lines`
fn assignment_lines(
    cx: &Cx<'_>,
    on: &Operators,
    assigns: &Assignments,
    lines: impl Iterator<Item = u32>,
) -> impl Iterator<Item = u32> {
    let is_assignment = move |line: u32| assigns.0[line as usize - 1];
    let interrupts = move |line: u32| on.on(line).is_some() && !is_assignment(line);
    relevant_lines(cx, lines, interrupts).filter(move |&line| is_assignment(line))
}

/// Those of the lines, which go up or down from one, that are in its group: at its
/// indentation, up to a blank line, one that is less deep, or a boundary.
pub fn relevant_lines(
    cx: &Cx<'_>,
    lines: impl Iterator<Item = u32>,
    is_boundary: impl Fn(u32) -> bool,
) -> impl Iterator<Item = u32> {
    let mut lines = lines.peekable();
    let start = lines.peek().copied().unwrap_or(1);
    let indentation = indentation_of(cx.line_text(start));
    lines
        .scan(true, move |was_at_level, line| {
            let text = cx.line_text(line);
            let is_blank = text.trim().is_empty();
            let own = indentation_of(text);
            if (line != start && is_boundary(line))
                || (own < indentation && !is_blank)
                || (*was_at_level && is_blank)
            {
                return None;
            }
            if !is_blank {
                *was_at_level = own == indentation;
            }
            Some((line, own == indentation))
        })
        .filter_map(|(line, counts)| counts.then_some(line))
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
