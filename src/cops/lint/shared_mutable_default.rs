//! Adapted from RuboCop's `lint/shared_mutable_default.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::util::sent_to;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/SharedMutableDefault", |_| Ok(SharedMutableDefault))
}

struct SharedMutableDefault;

impl Cop for SharedMutableDefault {
    fn interests(&self) -> Interests {
        Interests::new().consts(&["Hash"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let call = Some(node).filter(|it| it.is_global_const("Hash"));
        let Some(call) = call.and_then(sent_to).filter(|it| it.is_method("new")) else {
            return;
        };
        let arguments: Vec<_> = call.arguments().collect();
        let is_shared = match arguments[..] {
            [default] => is_mutable(default) && !is_capacity(default),
            [default, capacity] => is_mutable(default) && is_capacity(capacity),
            _ => false,
        };
        if is_shared {
            let message = "Do not create a Hash with a mutable default value as the default \
                           value can accidentally be changed.";
            cx.offense(call, message);
        }
    }
}

fn is_mutable(node: Node<'_>) -> bool {
    let is_collection = |it: Node<'_>| it.is_global_const("Array") || it.is_global_const("Hash");
    node.is_any(&[Kind::Array, Kind::Hash])
        || node.kind() == Kind::Send
            && node.is_method("new")
            && !node.has_arguments()
            && node.receiver().is_some_and(is_collection)
}

/// `capacity_keyword_argument?`
fn is_capacity(node: Node<'_>) -> bool {
    let mut pairs = node.children();
    let key = pairs.next().filter(|_| node.kind() == Kind::Hash);
    let key = key.filter(|it| it.kind() == Kind::Pair).and_then(Node::key);
    pairs.is_empty()
        && key.is_some_and(|it| it.kind() == Kind::Sym && it.name() == Some("capacity"))
}
