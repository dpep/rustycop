//! Comments on a node's lines: RuboCop's `CommentsHelp`.

use super::parentheses::has_parentheses;
use crate::plugin::{Cx, Kind, Node, Part, Slot, Span};

/// `contains_comments?`
pub fn contains_comments(node: Node<'_>, cx: &Cx<'_>) -> bool {
    comments_on_lines(node, cx).next().is_some()
}

/// `comments_in_range`, which leaves out the last line.
pub fn comments_on_lines<'a>(node: Node<'_>, cx: &Cx<'a>) -> impl Iterator<Item = Span> + use<'a> {
    let lines = node.first_line()..end_line(node, cx);
    let comments = lines.filter_map(|line| cx.comment_on_line(line));
    comments.map(|it| it.span).collect::<Vec<_>>().into_iter()
}

/// `comments_contain_disables?`: whether directives turn a cop off for some of these lines.
/// An offense there only shows with `--ignore-disable-comments`.
///
/// # Panics
/// Unless the cop's `interests` say `directives()`.
pub fn comments_contain_disables(node: Node<'_>, cop: &str, cx: &Cx<'_>) -> bool {
    let (first, end) = (node.first_line(), end_line(node, cx));
    let directives = cx.directives();
    let mut disabled = directives.disabled_lines().filter(|lines| lines.cop == cop);
    disabled.any(|lines| {
        let starts = lines.first.unwrap_or(0);
        let covers = starts <= first && lines.last.is_none_or(|last| last + 1 >= end);
        let is_inside = first <= starts && lines.last.is_some_and(|last| last < end);
        covers || is_inside
    })
}

/// `find_end_line`: where the next node starts or the parent ends.
fn end_line(node: Node<'_>, cx: &Cx<'_>) -> u32 {
    if node.kind().is_any_block() {
        return node.loc(Part::End).map_or(0, |end| cx.line(end.start));
    }
    if node.kind() == Kind::If && !node.is_modifier_form() {
        return end_of_branch(node, cx).unwrap_or(node.last_line());
    }
    let next = |parent: Node<'_>| {
        let next = parent.slots().nth(node.sibling_index()? + 1)?;
        match next {
            Slot::Node(next) if next.has_span() => Some(next.first_line()),
            _ => None,
        }
    };
    let Some(parent) = node.parent() else {
        return node.last_line();
    };
    next(parent).unwrap_or_else(|| match parent.loc(Part::End) {
        Some(end) => cx.line(end.start),
        None => parent.first_line(),
    })
}

/// Where the first branch of an `if` ends.
fn end_of_branch(node: Node<'_>, cx: &Cx<'_>) -> Option<u32> {
    let line = |at: Option<Span>| at.map(|at| cx.line(at.start));
    if let Some(keyword) = node.loc(Part::Else) {
        return Some(cx.line(keyword.start));
    }
    if node.is_ternary() {
        return node.else_branch().map(Node::first_line);
    }
    if node.is_elsif() {
        return line(node.ancestors().find(|it| it.is_if())?.loc(Part::End));
    }
    let around = node.parent().filter(|_| node.is_if())?;
    line(around.loc(Part::End)).filter(|_| has_parentheses(around))
}
