//! Adapted from RuboCop's `security/marshal_load.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Security/MarshalLoad", |_config| Ok(MarshalLoad))
}

struct MarshalLoad;

impl Cop for MarshalLoad {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["load", "restore"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let is_marshal = |it: Option<Node<'_>>| it.is_some_and(|it| it.is_global_const("Marshal"));
        let is_copy = |argument: Node<'_>| {
            argument.kind() == Kind::Send
                && argument.is_method("dump")
                && is_marshal(argument.receiver())
        };
        let (Some(method), Some(selector)) = (node.method_name(), node.selector()) else {
            return;
        };
        if is_marshal(node.receiver())
            && matches!(node.arguments().count(), 1 | 2)
            && !node.first_argument().is_some_and(is_copy)
        {
            cx.offense(selector, format!("Avoid using `Marshal.{method}`."));
        }
    }
}
