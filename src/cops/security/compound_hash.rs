//! Adapted from RuboCop's `security/compound_hash.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

const COMBINATORS: [&str; 4] = ["^", "+", "*", "|"];

pub(crate) fn def() -> CopDef {
    CopDef::new("Security/CompoundHash", |_| Ok(CompoundHash))
}

struct CompoundHash;

impl Cop for CompoundHash {
    fn interests(&self) -> Interests {
        Interests::new()
            .kinds(&[Kind::OpAsgn])
            .sends(&COMBINATORS)
            .calls(&["hash"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if is_combinator(node) {
            let mut ancestors = node.ancestors();
            if ancestors.any(is_hash_method) && !node.ancestors().any(is_combinator) {
                let message = "Use `[...].hash` instead of combining hash values manually.";
                cx.offense(node, message);
            }
        } else if is_call_of_hash(node) {
            let array = node.receiver().filter(|it| it.kind() == Kind::Array);
            if node.kind() == Kind::Send && array.is_some_and(|it| it.children().count() == 1) {
                let message = "Delegate hash directly without wrapping in an array when only \
                               using a single value.";
                cx.offense(node, message);
            }
            if is_element_of_hashed_array(node) {
                let message = "Calling .hash on elements of a hashed array is redundant.";
                cx.offense(node, message);
            }
        }
    }
}

/// `bad_hash_combinator?`
fn is_combinator(node: Node<'_>) -> bool {
    match node.kind() {
        Kind::OpAsgn => node.operator().is_some_and(|it| COMBINATORS.contains(&it)),
        Kind::Send => {
            COMBINATORS.iter().any(|name| node.is_method(name)) && node.arguments().count() == 1
        }
        _ => false,
    }
}

fn is_call_of_hash(node: Node<'_>) -> bool {
    node.kind().is_call() && node.is_method("hash") && !node.has_arguments()
}

fn is_element_of_hashed_array(node: Node<'_>) -> bool {
    let array = node.parent().filter(|it| it.kind() == Kind::Array);
    let call = array.and_then(Node::parent);
    call.is_some_and(|call| call.kind() == Kind::Send && is_call_of_hash(call))
}

/// `hash_method_definition?`
fn is_hash_method(node: Node<'_>) -> bool {
    let is_named_hash = match node.kind() {
        Kind::Def | Kind::Defs => node.is_method("hash"),
        Kind::Block => node.send_node().is_some_and(|call| {
            let mut arguments = call.arguments();
            let is_hash = |it: Node<'_>| it.kind() == Kind::Sym && it.name() == Some("hash");
            call.kind() == Kind::Send
                && (call.is_method("define_method") || call.is_method("define_singleton_method"))
                && arguments.next().is_some_and(is_hash)
                && arguments.next().is_none()
        }),
        _ => false,
    };
    is_named_hash && !node.has_arguments()
}
