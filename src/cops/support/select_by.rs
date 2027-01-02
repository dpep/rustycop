//! What RuboCop's cops for `grep` have in common: `SelectByKind`, `SelectByRange` and
//! `SelectByRegexp`.

use super::util::{only, only_parameter};
use crate::plugin::{Cx, Kind, Node, Span};

/// `receiver_allowed?`: on a hash, `grep` would give the pairs as arrays.
pub fn is_on_hash(block: Node<'_>) -> bool {
    block.receiver().is_some_and(is_hash)
}

fn is_hash(node: Node<'_>) -> bool {
    let is_hash_class = |it: Node<'_>| it.kind() == Kind::Const && it.name() == Some("Hash");
    let call = match node.kind() {
        Kind::Hash => return true,
        Kind::Const => return node.is_global_const("ENV"),
        Kind::Block => node.send_node().filter(|it| it.is_method("new")),
        _ => Some(node),
    };
    call.filter(|it| it.kind().is_call())
        .is_some_and(|call| match call.method_name() {
            Some("new" | "[]") => call.receiver().is_some_and(is_hash_class),
            Some("to_h" | "to_hash") => true,
            _ => false,
        })
}

/// `grep` for a block that selects what it asks for, `grep_v` for one that leaves it out
pub fn grep(block: Node<'_>, is_negated: bool) -> &'static str {
    match is_negated != block.is_method("reject") {
        true => "grep_v",
        false => "grep",
    }
}

/// From the method's name to the end of its block
pub fn from_name(block: Node<'_>) -> Option<Span> {
    let name = block.send_node()?.selector()?;
    Some(name.to(block.span()))
}

/// Reports the block, for which `grep(pattern)` says the same.
pub fn report<'a>(
    block: Node<'a>,
    is_negated: bool,
    pattern: Node<'a>,
    what: &str,
    cx: &mut Cx<'a>,
) {
    let grep = grep(block, is_negated);
    let method = block.method_name().unwrap_or_default();
    let message = format!("Prefer `{grep}` to `{method}` with a {what}.");
    cx.offense_with_fix(block, message, |fixer, _| {
        if let Some(at) = from_name(block) {
            fixer.replace(at, format!("{grep}({})", pattern.source()));
        }
    });
}

/// The class in `x.is_a?(Class)`, if `x` is the block's only parameter
pub fn checked_class<'a>(block: Node<'a>, check: Node<'a>, methods: &[&str]) -> Option<Node<'a>> {
    let parameter = only_parameter(block)?;
    let asked = check.receiver().filter(|_| check.kind() == Kind::Send)?;
    let is_parameter = asked.kind() == Kind::Lvar && asked.name() == Some(parameter);
    let class = only(check.arguments())?;
    (is_parameter && methods.contains(&check.method_name()?)).then_some(class)
}
