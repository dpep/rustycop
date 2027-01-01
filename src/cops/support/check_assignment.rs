//! Assignments and the values they give: RuboCop's `CheckAssignment`.

use crate::plugin::{Interests, Kind, Node};

/// Every kind of assignment, and setters: `on_send`, where the cop goes on only with an
/// operator.
pub fn assignments() -> Interests {
    Interests::new()
        .kinds(Kind::EQUALS_ASGN)
        .kinds(Kind::SHORTHAND_ASGN)
        .setters()
}

/// `extract_rhs`: the value assigned, or the last argument of a call.
pub fn extract_rhs(node: Node<'_>) -> Option<Node<'_>> {
    if node.kind().is_call() {
        node.last_argument()
    } else {
        node.rhs().filter(|_| node.is_any(Kind::ASSIGNMENTS))
    }
}

/// The assignment or call that is given this node, or what calls on it return, such as
/// `a` of `a = if b ... end.c`.
pub fn assignment_of(node: Node<'_>) -> Option<Node<'_>> {
    let mut value = node;
    loop {
        let parent = value.parent()?;
        let is_value = |part: Option<Node<'_>>| part.is_some_and(|part| part.is(value));
        if is_value(extract_rhs(parent)) {
            return Some(parent);
        }
        let kind = parent.kind();
        let is_chained = kind.is_call() && is_value(parent.receiver())
            || kind.is_any_block() && is_value(parent.send_node());
        if !is_chained {
            return None;
        }
        value = parent;
    }
}
