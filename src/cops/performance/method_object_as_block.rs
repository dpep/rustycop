//! Adapted from rubocop-performance's `performance/method_object_as_block.rb` (MIT, Copyright (c) 2012-26 Bozhidar Batsov).

use crate::cops::support::util::only;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

const MESSAGE: &str = "Use block explicitly instead of block-passing a method object.";

pub(crate) fn def() -> CopDef {
    CopDef::new("Performance/MethodObjectAsBlock", |_| {
        Ok(MethodObjectAsBlock)
    })
}

struct MethodObjectAsBlock;

impl Cop for MethodObjectAsBlock {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::BlockPass])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let is_method = |it: Node<'_>| {
            it.kind() == Kind::Send
                && it.is_method("method")
                && only(it.arguments()).is_some_and(|name| name.kind() == Kind::Sym)
        };
        if node.first_child().is_some_and(is_method)
            && node.parent().is_some_and(|it| it.kind() == Kind::Send)
        {
            cx.offense(node, MESSAGE);
        }
    }
}
