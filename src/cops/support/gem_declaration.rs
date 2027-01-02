//! RuboCop's `GemDeclaration`.

use crate::plugin::{Kind, Node};

/// `gem_declaration?`
pub fn is_gem_declaration(node: Node<'_>) -> bool {
    node.is_command("gem")
        && node
            .first_argument()
            .is_some_and(|it| it.kind() == Kind::Str)
}
