//! Calls of `dig`: RuboCop's `DigHelp`.

use crate::plugin::{Kind, Node};

/// `dig?`
pub fn is_dig(call: Node<'_>) -> bool {
    call.kind().is_call()
        && call.is_method("dig")
        && call.has_arguments()
        && !call
            .arguments()
            .any(|it| it.is_any(&[Kind::Hash, Kind::BlockPass]))
}
