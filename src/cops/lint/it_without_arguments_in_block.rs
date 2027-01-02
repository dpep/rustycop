//! Adapted from RuboCop's `lint/it_without_arguments_in_block.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/ItWithoutArgumentsInBlock", |_| {
        Ok(ItWithoutArgumentsInBlock)
    })
    .max_ruby(3, 3)
}

struct ItWithoutArgumentsInBlock;

impl Cop for ItWithoutArgumentsInBlock {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["it"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let is_plain = node.receiver().is_none()
            && !node.has_arguments()
            && !node.is_parenthesized()
            && !node.has_block();
        let block = node.ancestors().find(|it| it.kind() == Kind::Block);
        let args = block.filter(|_| is_plain).and_then(Node::args);
        // `||` says that there are none.
        if args.is_some_and(|it| it.children().is_empty() && !it.has_span()) {
            let message = "`it` calls without arguments will refer to the first block param in \
                           Ruby 3.4; use `it()` or `self.it`.";
            cx.offense(node, message);
        }
    }
}
