//! From places in the code to the nodes there.

use crate::plugin::{Cx, Kind, Node};

/// The nodes of a kind that have one of these places in them, in the order of the tree, and
/// perhaps some in or around heredocs that have none. For a cop that wants few nodes of a
/// kind that is everywhere, and can tell from the text where they might be: a callback for
/// each costs more.
pub fn nodes_at<'a>(cx: &Cx<'a>, kind: Kind, places: &[u32]) -> Vec<Node<'a>> {
    let has_place = |node: Node<'a>| {
        let at = node.span();
        let next = places.partition_point(|&place| place < at.start);
        places.get(next).is_some_and(|&place| place < at.end)
    };
    let mut found = Vec::new();
    let mut open: Vec<Node<'a>> = cx
        .root()
        .filter(|_| !places.is_empty())
        .into_iter()
        .collect();
    while let Some(node) = open.pop() {
        // What is in a heredoc isn't in the span of the nodes around it.
        if !has_place(node) && !node.is_heredoc() && node.heredocs().next().is_none() {
            continue;
        }
        if node.kind() == kind {
            found.push(node);
        }
        let first = open.len();
        open.extend(node.children());
        open[first..].reverse();
    }
    found
}
