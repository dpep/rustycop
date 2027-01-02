//! Adapted from RuboCop's `lint/rand_one.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Literal, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/RandOne", |_config| Ok(RandOne))
}

struct RandOne;

impl Cop for RandOne {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["rand"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let receiver = node.receiver();
        let is_kernel = receiver.is_none_or(|receiver| receiver.is_global_const("Kernel"));
        let is_one = |max: Node<'_>| match max.value() {
            Some(Literal::Int(max)) => max.abs() == 1,
            Some(Literal::Float(max)) => max.abs() == 1.0,
            _ => false,
        };
        let has_one = node.arguments().count() == 1 && node.first_argument().is_some_and(is_one);
        if is_kernel && has_one {
            let call = node.source();
            let message =
                format!("`{call}` always returns `0`. Perhaps you meant `rand(2)` or `rand`?");
            cx.offense(node, message);
        }
    }
}
