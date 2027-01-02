//! Adapted from RuboCop's `style/hash_fetch_chain.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::ignored_node::{ignore_node, is_ignored_node};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/HashFetchChain", |_| Ok(HashFetchChain)).min_ruby(2, 3)
}

struct HashFetchChain;

impl Cop for HashFetchChain {
    fn interests(&self) -> Interests {
        Interests::new().calls(&["fetch"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let gives_nil = node
            .last_argument()
            .is_some_and(|it| it.kind() == Kind::Nil);
        if !gives_nil || is_ignored_node(cx, node) {
            return;
        }
        let mut keys = Vec::new();
        let mut first = node;
        let mut next = Some(node);
        while let Some((call, key)) = next.and_then(|it| Some((it, dug_key(it)?))) {
            ignore_node(cx, call);
            keys.push(key.source());
            first = call;
            next = call.receiver();
        }
        let Some(name) = first.selector().filter(|_| keys.len() > 1) else {
            return;
        };
        keys.reverse();
        let prefer = format!("dig({})", keys.join(", "));
        let at = name.to(node.span());
        cx.offense_with_fix(at, format!("Use `{prefer}` instead."), |fixer, _| {
            fixer.replace(at, prefer);
        });
    }
}

/// `diggable?`: the key, if the call falls back to `nil` or an empty hash
fn dug_key(call: Node<'_>) -> Option<Node<'_>> {
    let mut arguments = call.arguments();
    let (key, default) = (arguments.next()?, arguments.next()?);
    let is_nothing = match default.kind() {
        Kind::Nil => true,
        Kind::Hash => default.children().is_empty(),
        Kind::Send => {
            let receiver = default.receiver();
            default.is_method("new")
                && !default.has_arguments()
                && receiver.is_some_and(|it| it.is_global_const("Hash"))
        }
        _ => false,
    };
    (call.kind().is_call() && call.is_method("fetch") && arguments.is_empty() && is_nothing)
        .then_some(key)
}
