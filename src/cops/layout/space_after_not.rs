//! Adapted from RuboCop's `layout/space_after_not.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/SpaceAfterNot", |_config| Ok(SpaceAfterNot))
}

struct SpaceAfterNot;

impl Cop for SpaceAfterNot {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["!"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let receiver = node.receiver().filter(|_| node.is_prefix_bang());
        let (Some(receiver), Some(selector)) = (receiver, node.selector()) else {
            return;
        };
        let is_complement = receiver.kind() == Kind::Send
            && receiver.is_unary_operation()
            && receiver.is_method("~");
        let (start, end) = (selector.end, receiver.span().start);
        if start >= end || is_complement {
            return;
        }
        let space = Span::new(start, end);
        let message = "Do not leave space between `!` and its argument.";
        cx.offense_with_fix(node, message, |fixer, _| fixer.remove(space));
    }
}
