//! Adapted from RuboCop's `lint/each_with_object_argument.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/EachWithObjectArgument", |_config| {
        Ok(EachWithObjectArgument)
    })
}

struct EachWithObjectArgument;

impl Cop for EachWithObjectArgument {
    fn interests(&self) -> Interests {
        Interests::new().calls(&["each_with_object"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let is_immutable = |it: Node<'_>| it.is_literal() && !it.kind().is_mutable_literal();
        if node.arguments().count() == 1 && node.first_argument().is_some_and(is_immutable) {
            cx.offense(
                node,
                "The argument to each_with_object cannot be immutable.",
            );
        }
    }
}
