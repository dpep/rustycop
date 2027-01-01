//! Nodes that a cop has dealt with: RuboCop's `IgnoredNode`.

use crate::plugin::{Cx, Node, NodeId, Part};

#[derive(Default)]
struct Ignored {
    nodes: Vec<NodeId>,
    /// Where each starts, and the furthest end of it and those before it. In
    /// order, so that a lookup is a search.
    starts: Vec<u32>,
    ends: Vec<u32>,
}

/// Leaves out the node from now on, and with `is_part_of_ignored_node` what is
/// inside it, for this cop and file.
pub fn ignore_node(cx: &mut Cx<'_>, node: Node<'_>) {
    let start = node.span().start;
    let mut end = node.loc(Part::HeredocEnd).unwrap_or(node.span()).end;
    let ignored: &mut Ignored = cx.state();
    ignored.nodes.push(node.id());
    let at = ignored.starts.partition_point(|&other| other <= start);
    if at > 0 {
        end = end.max(ignored.ends[at - 1]);
    }
    ignored.starts.insert(at, start);
    ignored.ends.insert(at, end);
    for later in &mut ignored.ends[at + 1..] {
        *later = (*later).max(end);
    }
}

pub fn is_ignored_node(cx: &mut Cx<'_>, node: Node<'_>) -> bool {
    cx.state::<Ignored>().nodes.contains(&node.id())
}

/// An ignored node covers it, up to the end of a heredoc's body.
pub fn is_part_of_ignored_node(cx: &mut Cx<'_>, node: Node<'_>) -> bool {
    let span = node.span();
    let ignored: &mut Ignored = cx.state();
    let before = ignored.starts.partition_point(|&start| start <= span.start);
    before > 0 && ignored.ends[before - 1] >= span.end
}
