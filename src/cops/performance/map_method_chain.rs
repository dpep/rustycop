//! Adapted from rubocop-performance's `performance/map_method_chain.rb` (MIT, Copyright (c) 2012-26 Bozhidar Batsov).

use crate::cops::support::ignored_node::{ignore_node, is_part_of_ignored_node};
use crate::cops::support::range_help::from_selector;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Performance/MapMethodChain", |_| Ok(MapMethodChain))
}

struct MapMethodChain;

impl Cop for MapMethodChain {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["map", "collect"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(last) = passed_symbol(node) else {
            return;
        };
        let mut methods = vec![last];
        let mut first = node;
        // Up to the first call that gets a symbol, and that has to be a `map` too.
        while let Some(call) = first.receiver().filter(|it| it.kind().is_call())
            && let Some(method) = passed_symbol(call)
        {
            if !call.is_method("map") && !call.is_method("collect") {
                return;
            }
            methods.push(method);
            first = call;
        }
        if methods.len() == 1 || is_part_of_ignored_node(cx, node) {
            return;
        }
        let Some(at) = from_selector(first, node) else {
            return;
        };
        methods.reverse();
        let (name, methods) = (first.method_name().unwrap_or_default(), methods.join("."));
        let message =
            format!("Use `{name} {{ |x| x.{methods} }}` instead of `{name}` method chain.");
        cx.offense(at, message);
        ignore_node(cx, node);
    }
}

/// `a` if the first argument is `&:a`
fn passed_symbol(call: Node<'_>) -> Option<&str> {
    let pass = call
        .first_argument()
        .filter(|it| it.kind() == Kind::BlockPass)?;
    pass.first_child()
        .filter(|it| it.kind() == Kind::Sym)?
        .name()
}
