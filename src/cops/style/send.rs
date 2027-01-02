//! Adapted from RuboCop's `style/send.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/Send", |_| Ok(Send))
}

struct Send;

impl Cop for Send {
    fn interests(&self) -> Interests {
        Interests::new().calls(&["send"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let message = "Prefer `Object#__send__` or `Object#public_send` to `send`.";
        if let Some(name) = node.selector().filter(|_| node.has_arguments()) {
            cx.offense(name, message);
        }
    }
}
