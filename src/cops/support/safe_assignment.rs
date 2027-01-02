//! RuboCop's `SafeAssignment`.

use crate::plugin::{Kind, Node};

/// `safe_assignment?`: an assignment in parentheses.
pub fn is_safe_assignment(condition: Node<'_>) -> bool {
    use Kind::*;
    let Some(only) = condition
        .first_child()
        .filter(|_| condition.child(1).is_none())
    else {
        return false;
    };
    only.is_any(&[Lvasgn, Ivasgn, Cvasgn, Gvasgn, Casgn, Masgn]) || only.is_setter_method()
}
