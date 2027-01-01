//! Comments on a node's lines: RuboCop's `CommentsHelp`.

use crate::plugin::{Cx, Node, Part, Slot};

/// `contains_comments?`, for a block or a statement, but not for an `if`.
pub fn contains_comments(node: Node<'_>, cx: &Cx<'_>) -> bool {
    (node.first_line()..end_line(node, cx)).any(|line| cx.comment_on_line(line).is_some())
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
