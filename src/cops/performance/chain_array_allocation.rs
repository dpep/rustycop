//! Adapted from rubocop-performance's `performance/chain_array_allocation.rb` (MIT, Copyright (c) 2012-26 Bozhidar Batsov).

use crate::cops::support::range_help::from_selector;
use crate::cops::support::util::only;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

/// For these there is a method that changes the array.
const CHANGES: [&str; 11] = [
    "collect", "compact", "flatten", "map", "reject", "reverse", "rotate", "select", "shuffle",
    "sort", "uniq",
];

const WITH_ARGUMENT: [&str; 5] = ["first", "last", "pop", "sample", "shift"];

const ALWAYS_NEW: [&str; 24] = [
    "*",
    "+",
    "-",
    "collect",
    "collect_concat",
    "compact",
    "drop",
    "drop_while",
    "filter_map",
    "flat_map",
    "flatten",
    "map",
    "reject",
    "reverse",
    "rotate",
    "select",
    "shuffle",
    "sort",
    "take",
    "take_while",
    "transpose",
    "uniq",
    "values_at",
    "|",
];

pub(crate) fn def() -> CopDef {
    CopDef::new("Performance/ChainArrayAllocation", |_| {
        Ok(ChainArrayAllocation)
    })
}

struct ChainArrayAllocation;

impl Cop for ChainArrayAllocation {
    fn interests(&self) -> Interests {
        Interests::new().sends(&CHANGES)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let (Some(receiver), Some(second)) = (node.receiver(), node.method_name()) else {
            return;
        };
        let Some(first) = new_array(receiver) else {
            return;
        };
        if second == "select" && !is_block_without_arguments(receiver) {
            return;
        }
        let Some(at) = from_selector(node, node) else {
            return;
        };
        let is_lazy = |it: Node<'_>| it.kind() == Kind::Send && it.is_method("lazy");
        if !node.descendants().any(is_lazy) {
            let message = format!(
                "Use unchained `{first}` and `{second}!` (followed by `return array` if required) instead of chaining `{first}...{second}`."
            );
            cx.offense(at, message);
        }
    }
}

/// The method that made the array, if this is a call to one that always makes one.
fn new_array(node: Node<'_>) -> Option<&str> {
    use Kind::{Cvar, Gvar, Int, Ivar, Lvar, Send};
    let (call, has_block) = match node.kind() {
        Kind::Send => (node, false),
        kind if kind.is_any_block() => (node.send_node()?, true),
        _ => return None,
    };
    let name = call.method_name().filter(|_| call.kind() == Send)?;
    if has_block {
        return (ALWAYS_NEW.contains(&name) && !call.has_arguments()).then_some(name);
    }
    if WITH_ARGUMENT.contains(&name) {
        let argument = only(call.arguments())?;
        return argument
            .is_any(&[Int, Lvar, Ivar, Cvar, Gvar, Send])
            .then_some(name);
    }
    (ALWAYS_NEW.contains(&name) || matches!(name, "zip" | "product")).then_some(name)
}

/// `enumerable_select_method?`
fn is_block_without_arguments(node: Node<'_>) -> bool {
    node.kind().is_any_block() && node.send_node().is_some_and(|call| !call.has_arguments())
}
