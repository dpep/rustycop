//! What RuboCop's `MapToHash` and `MapToSet` have in common.

use super::range_help::{Side, Space, with_surrounding_space};
use super::util::only;
use crate::plugin::{Cx, Fixer, Kind, Node, Part};

/// The `map` in `map { .. }.to_h` or `map(&:method).to_h`, if the last call has no block itself
pub fn mapped(to: Node<'_>) -> Option<Node<'_>> {
    let mapped = to
        .receiver()
        .filter(|_| !to.has_arguments() && !to.has_block())?;
    let call = mapped.send_node().unwrap_or(mapped);
    let is_map = call.kind().is_call() && (call.is_method("map") || call.is_method("collect"));
    let has_block = match mapped.kind().is_any_block() {
        true => !call.has_arguments(),
        false => only(call.arguments())
            .filter(|it| it.kind() == Kind::BlockPass)
            .and_then(Node::first_child)
            .is_some_and(|it| it.kind() == Kind::Sym),
    };
    (is_map && has_block).then_some(call)
}

/// Removes the call after the `map`, with the space before it.
pub fn remove_conversion(fixer: &mut Fixer, to: Node<'_>, cx: &Cx<'_>) {
    if let Some((dot, selector)) = to.loc(Part::Dot).zip(to.selector()) {
        let left = Space {
            side: Side::Left,
            ..Space::default()
        };
        fixer.remove(with_surrounding_space(cx, dot.to(selector), left));
    }
}
