//! Adapted from RuboCop's `lint/no_return_in_begin_end_blocks.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/NoReturnInBeginEndBlocks", |_| {
        Ok(NoReturnInBeginEndBlocks)
    })
}

struct NoReturnInBeginEndBlocks;

impl Cop for NoReturnInBeginEndBlocks {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Return])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        use Kind::*;
        let mut ancestors = node.ancestors();
        let is_scope =
            |it: Node<'_>| it.kind().is_any_def() || it.kind().is_any_block() && it.is_lambda();
        let around = ancestors.find(|it| it.kind() == Kwbegin || is_scope(*it));
        if around.is_none_or(|it| it.kind() != Kwbegin) {
            return;
        }
        let assignments = [Lvasgn, Ivasgn, Cvasgn, Gvasgn, Casgn, OrAsgn, OpAsgn];
        if ancestors.any(|it| it.is_any(&assignments)) {
            let message = "Do not `return` in `begin..end` blocks in assignment contexts.";
            cx.offense(node, message);
        }
    }
}
