//! Where a long line can be broken between arguments or elements: RuboCop's
//! `CheckLineBreakable`.

use crate::plugin::{Cx, Kind, Node, NodeId, Part};
use std::collections::HashMap;

/// Remembers, for one file, which collections spread over lines could be broken up.
#[derive(Default)]
pub struct LineBreakable(HashMap<NodeId, bool>);

impl LineBreakable {
    /// The element of a call, method definition, array or hash to put on a new line.
    pub fn extract_breakable_node<'a>(
        &mut self,
        node: Node<'a>,
        max: i64,
        cx: &Cx<'a>,
    ) -> Option<Node<'a>> {
        let elements = elements(node)?;
        let line = node.first_line();
        if node.kind().is_call() && is_chained_to_heredoc(node)
            || !is_breakable(node)
            || i64::from(cx.source().line_length(line)) <= max
            || cx.comment_on_line(line).is_some()
            || self.is_left_alone(node)
        {
            return None;
        }
        first_over_limit(node, &elements, max, cx)
    }

    /// `safe_to_ignore?`
    fn is_left_alone(&mut self, node: Node<'_>) -> bool {
        let is_spread = if node.kind().is_any_def() {
            let last = node.last_argument();
            last.is_some_and(|last| last.last_line() != node.first_line())
        } else {
            node.is_multiline()
        };
        is_spread || is_in_breakable_on_same_line(node) || self.is_in_collection_to_break_up(node)
    }

    fn is_in_collection_to_break_up(&mut self, node: Node<'_>) -> bool {
        for around in node.ancestors().filter(|a| !a.kind().is_any_def()) {
            if !is_breakable(around) {
                continue;
            }
            let could_be = self.0.entry(around.id());
            return *could_be
                .or_insert_with(|| could_be_broken_up(&elements(around).unwrap_or_default()));
        }
        false
    }
}

/// What a line break can go between. The pairs of a hash without braces count as
/// arguments.
fn elements(node: Node<'_>) -> Option<Vec<Node<'_>>> {
    let kind = node.kind();
    if kind.is_any_def() {
        return Some(node.arguments().collect());
    }
    if matches!(kind, Kind::Array | Kind::Hash) {
        return Some(node.children().collect());
    }
    if !kind.is_call() {
        return None;
    }
    let mut elements: Vec<_> = node.arguments().collect();
    if let Some(&last) = elements.last()
        && last.kind() == Kind::Hash
        && !last.has_braces()
    {
        elements.pop();
        elements.extend(last.children());
    }
    Some(elements)
}

/// Whether there are two elements to break a line between. Asked of everything around a
/// node, so it doesn't look at the others.
fn is_breakable(node: Node<'_>) -> bool {
    match node.kind() {
        Kind::Hash if node.loc(Part::Begin).is_none() => false,
        Kind::Array | Kind::Hash => node.children().nth(1).is_some(),
        kind if kind.is_call() => {
            let mut arguments = node.arguments();
            let first = arguments.next();
            let is_bare = |first: &Node<'_>| first.kind() == Kind::Hash && !first.has_braces();
            arguments.next().is_some()
                || first
                    .filter(is_bare)
                    .is_some_and(|hash| hash.children().nth(1).is_some())
        }
        kind => kind.is_any_def() && node.arguments().nth(1).is_some(),
    }
}

fn first_over_limit<'a>(
    node: Node<'a>,
    elements: &[Node<'a>],
    max: i64,
    cx: &Cx<'a>,
) -> Option<Node<'a>> {
    let line = node.first_line();
    let elements = &elements[usize::from(!is_first_movable(node))..];
    let fits = |element: &&Node<'_>| {
        let start = element.span().start;
        i64::from(cx.column(start)) <= max && cx.line(start) == line
    };
    let mut over = elements.iter().take_while(fits).count();
    if !node.kind().is_any_def()
        && let Some(heredoc) = heredoc_start(node)
    {
        // Nothing after it can go to a new line.
        let safe = elements.iter().rposition(|e| e.span().start <= heredoc)?;
        if safe == 0 && elements[0].span().end > heredoc {
            return None;
        }
        over = over.min(safe + 1);
    }
    elements.get(over.saturating_sub(1)).copied()
}

/// Without parentheses, the first argument has to stay where it is.
fn is_first_movable(node: Node<'_>) -> bool {
    if node.kind().is_any_def() {
        return node.args().is_some_and(|a| a.loc(Part::Begin).is_some());
    }
    !node.kind().is_call()
        || node.is_parenthesized()
        || node.first_argument().is_some_and(Node::is_heredoc)
}

fn heredoc_start(node: Node<'_>) -> Option<u32> {
    let children = match node.kind().is_call() {
        true => node.arguments(),
        false => node.children(),
    };
    let mut inside = children.flat_map(Node::each_node);
    inside
        .find(|node| node.is_heredoc())
        .map(|heredoc| heredoc.span().start)
}

fn is_in_breakable_on_same_line(node: Node<'_>) -> bool {
    let line = node.first_line();
    let around = node.ancestors().take_while(|a| a.first_line() == line);
    around.filter(|a| !a.kind().is_any_def()).any(is_breakable)
}

fn could_be_broken_up(elements: &[Node<'_>]) -> bool {
    let (Some(first), Some(last)) = (elements.first(), elements.last()) else {
        return false;
    };
    first.first_line() != last.last_line()
        && elements
            .windows(2)
            .any(|pair| pair[0].last_line() >= pair[1].first_line())
}

fn is_chained_to_heredoc(call: Node<'_>) -> bool {
    std::iter::successors(call.receiver(), |node| node.receiver()).any(Node::is_heredoc)
}
