//! Adapted from RuboCop's `lint/ensure_return.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/EnsureReturn", |_config| Ok(EnsureReturn))
}

struct EnsureReturn;

impl Cop for EnsureReturn {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Ensure])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(branch) = node.ensure_branch() else {
            return;
        };
        for it in branch.each_node().filter(|it| it.kind() == Kind::Return) {
            let mut around = it.ancestors().take_while(|around| !around.is(node));
            let is_in_scope = around.any(|around| {
                around.kind().is_any_def() || around.kind().is_any_block() && around.is_lambda()
            });
            if !is_in_scope {
                cx.offense(it, "Do not return from an `ensure` block.");
            }
        }
    }
}
