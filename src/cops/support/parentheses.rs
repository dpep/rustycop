//! Removing parentheses: RuboCop's `Parentheses` and `ParenthesesCorrector`.

use super::range_help::{Side, Space, by_whole_lines, with_surrounding_space};
use super::util::is_space;
use crate::plugin::{Cx, Fixer, Kind, Node, Part, Slot, Span};

/// `parentheses?`
pub fn has_parentheses(node: Node<'_>) -> bool {
    node.loc_is(Part::End, ")")
}

/// `parens_required?`: a word would run into the code inside, as in `if(a)`.
pub fn separate_words(cx: &Cx<'_>, node: Node<'_>) -> bool {
    let text = cx.source().text().as_bytes();
    let span = node.span();
    // At the start of a file RuboCop looks at the last character.
    let before = (span.start as usize)
        .checked_sub(1)
        .unwrap_or(text.len() - 1);
    let is_word = |at: usize| text.get(at).is_some_and(u8::is_ascii_lowercase);
    is_word(before) || is_word(span.end as usize)
}

/// Removes the parentheses of a `begin`, with the space inside them.
pub fn remove_parentheses(fixer: &mut Fixer, node: Node<'_>, cx: &Cx<'_>) {
    let (Some(begin), Some(end)) = (node.loc(Part::Begin), node.loc(Part::End)) else {
        return;
    };
    let after = Space {
        side: Side::Right,
        whitespace: true,
        ..Space::default()
    };
    fixer.remove(with_surrounding_space(cx, begin, after));

    let left = Space {
        side: Side::Left,
        ..Space::default()
    };
    let rest = code_after(end, cx);
    if heredoc_ends_before(end, node) && is_chain(rest) {
        fixer.replace(with_surrounding_space(cx, end, left), "\n");
    } else {
        let newlines = !(comment_precedes(end, node, cx) && is_code(rest));
        fixer.remove(with_surrounding_space(cx, end, Space { newlines, ..left }));
    }
    remove_comma_alone(fixer, end, node, cx);

    let question = node.parent().and_then(|parent| parent.loc(Part::Question));
    if question.is_some_and(|question| cx.column(question.start) == cx.column(end.start) + 1) {
        fixer.insert_after(end, " ");
    }
}

/// `heredoc_strands_code_after_close_paren?`: without the parentheses, the code
/// after them would follow the end of a heredoc.
pub fn strands_code_after_heredoc(node: Node<'_>, cx: &Cx<'_>) -> bool {
    node.loc(Part::End).is_some_and(|end| {
        let rest = code_after(end, cx);
        heredoc_ends_before(end, node)
            && !rest.is_empty()
            && !rest.starts_with(',')
            && !is_chain(rest)
    })
}

fn is_chain(code: &str) -> bool {
    code.starts_with('.') || code.starts_with("&.")
}

fn is_code(rest: &str) -> bool {
    !rest.is_empty() && !rest.starts_with('#')
}

/// The rest of the line.
fn code_after<'a>(end: Span, cx: &Cx<'a>) -> &'a str {
    let line = cx.source().line_span(cx.line(end.end));
    cx.text(Span::new(end.end, line.end))
        .trim_start_matches(is_space)
}

fn heredoc_ends_before(end: Span, node: Node<'_>) -> bool {
    let Some(last) = node.children().last() else {
        return false;
    };
    let mut ends = last
        .each_node()
        .filter_map(|inner| inner.loc(Part::HeredocEnd));
    ends.any(|heredoc_end| heredoc_end.end <= end.start)
}

/// A comment is between the code and the closing parenthesis.
fn comment_precedes(end: Span, node: Node<'_>, cx: &Cx<'_>) -> bool {
    let Some(last) = node
        .children()
        .last()
        .filter(|last| last.span().end < end.start)
    else {
        return false;
    };
    let between = cx.text(Span::new(last.span().end, end.start));
    between
        .find('#')
        .is_some_and(|at| between[at..].contains('\n'))
}

/// Moves a comma that follows a parenthesis on a line of its own up to the code.
fn remove_comma_alone(fixer: &mut Fixer, end: Span, node: Node<'_>, cx: &Cx<'_>) {
    let line = by_whole_lines(cx, end);
    let code = cx.text(line).trim_start_matches(is_space);
    let after = code
        .strip_prefix(')')
        .map(|rest| rest.trim_start_matches(is_space));
    if !after.is_some_and(|rest| rest.starts_with(',')) {
        return;
    }
    let space = Space {
        side: Side::Left,
        newlines: true,
        whitespace: true,
        continuations: true,
    };
    let mut range = with_surrounding_space(cx, end, space);
    let heredoc = node.children().last().filter(|last| last.is_heredoc());
    if let Some(heredoc) = heredoc {
        let comma = cx.text(Span::new(end.end, line.end)).find(',').unwrap_or(0) + 1;
        range.end += comma as u32;
        fixer.remove(range);
        fixer.insert_after(heredoc, ",");
    } else {
        fixer.remove(range);
    }
}

/// The child of a `begin` that has one.
pub fn inside_parentheses(node: Node<'_>) -> Option<Node<'_>> {
    let mut children = node.children();
    let inside = children.next().filter(|_| node.kind() == Kind::Begin)?;
    children.next().is_none().then_some(inside)
}

/// The only child is a `begin`: `only_begin_arg?`.
pub fn only_begin(node: Node<'_>) -> Option<Node<'_>> {
    let first = match node.slots().next()? {
        Slot::Node(first) if first.kind() == Kind::Begin => first,
        _ => return None,
    };
    has_one_part(node).then_some(first)
}

/// `children.one?`, which doesn't count a `nil`: of `while a; end`, `a` is all.
pub fn has_one_part(node: Node<'_>) -> bool {
    let parts = node.slots().filter(|part| !matches!(part, Slot::Nil));
    parts.count() == 1
}
