//! Example groups in a row that repeat something: rubocop-rspec's `RepeatedItems`.

use super::rspec::called;
use crate::plugin::{Cx, Kind, Node};

/// All groups of a sequence, if this is the first of several. Without those that are skipped or
/// pending.
pub fn example_groups_in_row<'a>(
    node: Node<'a>,
    is_group: impl Fn(Node<'a>) -> bool,
) -> Vec<Node<'a>> {
    let sequence = node.parent().filter(|parent| parent.kind() == Kind::Begin);
    let children = sequence.into_iter().flat_map(Node::children);
    let mut groups = children.filter(|child| is_group(*child));
    let (first, second) = (groups.next(), groups.next());
    if second.is_none() || first.is_none_or(|first| !first.is(node)) {
        return Vec::new();
    }
    let groups = first.into_iter().chain(second).chain(groups);
    groups.filter(|group| !is_skipped_inside(*group)).collect()
}

/// `skip_or_pending_inside_block?`, for a body that is nothing else.
fn is_skipped_inside(group: Node<'_>) -> bool {
    let is_skip = |it: Node<'_>| matches!(called(it), Some("skip" | "pending"));
    group.kind() == Kind::Block && group.children().any(is_skip)
}

/// Each with the lines of the others.
pub fn report<'a>(repeats: Vec<Vec<Node<'a>>>, part: &str, cx: &mut Cx<'a>) {
    for groups in repeats {
        for group in &groups {
            let lines = groups.iter().map(|group| group.first_line());
            let others: Vec<u32> = lines.filter(|line| *line != group.first_line()).collect();
            let name = group.send_node().and_then(Node::method_name);
            let name = name.unwrap_or_default();
            let message = format!("Repeated {name} block {part} on line(s) {others:?}");
            cx.offense(*group, message);
        }
    }
}
