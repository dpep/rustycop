//! Adapted from rubocop-performance's `performance/fixed_size.rb` (MIT, Copyright (c) 2012-26 Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

const MESSAGE: &str = "Do not compute the size of statically sized objects.";

pub(crate) fn def() -> CopDef {
    CopDef::new("Performance/FixedSize", |_| Ok(FixedSize))
}

struct FixedSize;

impl Cop for FixedSize {
    fn interests(&self) -> Interests {
        Interests::new().calls(&["count", "length", "size"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(object) = node.receiver() else {
            return;
        };
        let unpacked = match object.kind() {
            Kind::Array => Kind::Splat,
            Kind::Hash => Kind::Kwsplat,
            Kind::Str | Kind::Sym => Kind::Nil,
            _ => return,
        };
        if object.children().any(|it| it.kind() == unpacked)
            || node
                .first_argument()
                .is_some_and(|it| it.kind() != Kind::Str)
        {
            return;
        }
        let mut around = node.ancestors().map(Node::kind);
        if !around.any(|kind| kind == Kind::Casgn || kind.is_any_block()) {
            cx.offense(node, MESSAGE);
        }
    }
}
