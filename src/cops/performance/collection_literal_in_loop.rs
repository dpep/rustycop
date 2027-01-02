//! Adapted from rubocop-performance's `performance/collection_literal_in_loop.rb` (MIT, Copyright (c) 2012-26 Bozhidar Batsov).

use crate::cops::support::recursive_literal::is_literal_throughout;
use crate::cops::support::util::{ENUMERABLE, only};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

/// Beside those of `Enumerable`, what leaves an array as it is.
const ARRAY: [&str; 46] = [
    "&",
    "*",
    "+",
    "-",
    "<=>",
    "==",
    "[]",
    "assoc",
    "at",
    "bsearch",
    "bsearch_index",
    "combination",
    "deconstruct",
    "difference",
    "dig",
    "each_index",
    "empty?",
    "eql?",
    "fetch",
    "flatten",
    "hash",
    "index",
    "inspect",
    "intersection",
    "join",
    "last",
    "length",
    "pack",
    "permutation",
    "product",
    "rassoc",
    "repeated_combination",
    "repeated_permutation",
    "reverse",
    "rindex",
    "rotate",
    "sample",
    "shuffle",
    "size",
    "slice",
    "to_ary",
    "to_s",
    "transpose",
    "union",
    "values_at",
    "|",
];

/// The same for a hash
const HASH: [&str; 38] = [
    "<",
    "<=",
    "==",
    ">",
    ">=",
    "[]",
    "assoc",
    "dig",
    "each_key",
    "each_pair",
    "each_value",
    "empty?",
    "eql?",
    "fetch",
    "fetch_values",
    "flatten",
    "has_key?",
    "has_value?",
    "hash",
    "inspect",
    "invert",
    "key",
    "key?",
    "keys?",
    "length",
    "merge",
    "rassoc",
    "rehash",
    "size",
    "slice",
    "to_hash",
    "to_proc",
    "to_s",
    "transform_keys",
    "transform_values",
    "value?",
    "values",
    "values_at",
];

pub(crate) fn def() -> CopDef {
    CopDef::new("Performance/CollectionLiteralInLoop", |config| {
        Ok(CollectionLiteralInLoop {
            min_size: config.limit_or("MinSize", 1)?,
            has_fast_include: config.target_ruby() >= (3, 4),
        })
    })
}

struct CollectionLiteralInLoop {
    min_size: i64,
    /// Ruby makes no array for `[1, 2].include?(a)`.
    has_fast_include: bool,
}

impl Cop for CollectionLiteralInLoop {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Array, Kind::Hash])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let is_sent_to = |call: &Node<'_>| {
            call.kind() == Kind::Send && call.receiver().is_some_and(|it| it.is(node))
        };
        let Some(call) = node.parent().filter(is_sent_to) else {
            return;
        };
        let (class, methods) = match node.kind() {
            Kind::Array => ("Array", &ARRAY[..]),
            _ => ("Hash", &HASH[..]),
        };
        let name = call.method_name().unwrap_or_default();
        if (methods.contains(&name) || ENUMERABLE.contains(&name))
            && node.children().count() as i64 >= self.min_size
            && is_literal_throughout(node, Kind::is_basic_literal)
            && !(self.has_fast_include && class == "Array" && is_optimized(call))
            && is_in_loop(node)
        {
            cx.offense(
                node,
                format!(
                    "Avoid immutable {class} literals in loops. It is better to extract it into a local variable or a constant."
                ),
            );
        }
    }
}

/// `optimized_array_include?`
fn is_optimized(call: Node<'_>) -> bool {
    use Kind::{Ivar, Lvar, SelfRef, Send, Str};
    let Some(mut argument) = only(call.arguments()).filter(|_| call.is_method("include?")) else {
        return false;
    };
    while argument.kind() == Send {
        if argument.has_arguments() {
            return false;
        }
        match argument.receiver() {
            Some(receiver) => argument = receiver,
            None => break,
        }
    }
    argument.is_any(&[Str, SelfRef, Lvar, Ivar, Send])
}

fn is_in_loop(literal: Node<'_>) -> bool {
    literal.ancestors().any(|around| match around.kind() {
        Kind::Block => is_block_loop(around, literal),
        kind => Kind::LOOP.contains(&kind),
    })
}

/// `kernel_loop?`, and `node_within_enumerable_loop?`
fn is_block_loop(block: Node<'_>, literal: Node<'_>) -> bool {
    let Some(call) = block.send_node().filter(|it| it.kind() == Kind::Send) else {
        return false;
    };
    let (receiver, name) = (call.receiver(), call.method_name().unwrap_or_default());
    if name == "loop" {
        let is_kernel = |it: Node<'_>| it.source() == "Kernel" && it.kind() == Kind::Const;
        return receiver.is_none_or(is_kernel) && !call.has_arguments();
    }
    if !ENUMERABLE.contains(&name) {
        return false;
    }
    let Some(receiver) = receiver else {
        return true;
    };
    !receiver.contains(literal)
        && !receiver
            .each_node()
            .any(|it| it.kind() == literal.kind() && it.same_code(literal))
}
