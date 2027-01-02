//! `sort { |a, b| a <=> b }`: rubocop-performance's `SortBlock`.

use super::util::{only, two_parameters};
use crate::plugin::{Interests, Kind, Node};

pub fn interests() -> Interests {
    Interests::new().blocks_of(&["sort"])
}

/// The `sort` of a block that compares its parameters, for `is_reverse` the second one with the first.
pub fn sort_of(block: Node<'_>, is_reverse: bool) -> Option<Node<'_>> {
    let sort = block.send_node()?;
    if !sort.kind().is_call() || sort.has_arguments() {
        return None;
    }
    let (a, b) = two_parameters(block)?;
    let (left, right) = if is_reverse { (b, a) } else { (a, b) };
    let body = block.body()?;
    let is = |node: Node<'_>, name| node.kind() == Kind::Lvar && node.name() == Some(name);
    let is_comparison = body.kind() == Kind::Send
        && body.is_method("<=>")
        && is(body.receiver()?, left)
        && is(only(body.arguments())?, right);
    is_comparison.then_some(sort)
}
