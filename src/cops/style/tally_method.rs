//! Adapted from RuboCop's `style/tally_method.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::file_open::passes_method;
use crate::cops::support::util::{only, only_parameter, two_parameters};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Literal, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/TallyMethod", |_| Ok(TallyMethod)).min_ruby(2, 7)
}

struct TallyMethod;

impl Cop for TallyMethod {
    fn interests(&self) -> Interests {
        Interests::new().calls(&["each_with_object", "transform_values"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let (first, last, message) = if node.is_method("each_with_object") {
            let Some(block) = node.block_node().filter(|it| counts(*it)) else {
                return;
            };
            (node, block, "Use `tally` instead of `each_with_object`.")
        } else {
            let Some((group, last)) = grouped(node).zip(counted(node)) else {
                return;
            };
            let message = "Use `tally` instead of `group_by` and `transform_values`.";
            (group, last, message)
        };
        let Some(selector) = first.selector() else {
            return;
        };
        cx.offense_with_fix(selector, message, |fixer, _| {
            fixer.replace(selector.to(last.span()), "tally");
        });
    }
}

/// `each_with_object(Hash.new(0)) { |element, hash| hash[element] += 1 }`
fn counts(block: Node<'_>) -> bool {
    let is_int = |it: Node<'_>, value| it.value() == Some(Literal::Int(value));
    let hash = block.send_node().and_then(|call| only(call.arguments()));
    let is_new = hash.is_some_and(|hash| {
        hash.kind() == Kind::Send
            && hash.is_method("new")
            && hash.receiver().is_some_and(|it| it.is_global_const("Hash"))
            && only(hash.arguments()).is_some_and(|it| is_int(it, 0))
    });
    let Some((element, hash)) = two_parameters(block).filter(|_| is_new) else {
        return false;
    };
    let Some(addition) = block.body().filter(|it| it.kind() == Kind::OpAsgn) else {
        return false;
    };
    let is_variable = |it: Node<'_>, name: &str| it.kind() == Kind::Lvar && it.name() == Some(name);
    let is_count = |it: Node<'_>| {
        it.kind() == Kind::Send
            && it.is_method("[]")
            && it.receiver().is_some_and(|it| is_variable(it, hash))
            && only(it.arguments()).is_some_and(|it| is_variable(it, element))
    };
    addition.operator() == Some("+")
        && addition.lhs().is_some_and(is_count)
        && addition.rhs().is_some_and(|it| is_int(it, 1))
}

/// The `group_by(&:itself)` or `group_by { |x| x }` before the call
fn grouped(node: Node<'_>) -> Option<Node<'_>> {
    let groups = node.receiver()?;
    let call = groups.send_node().unwrap_or(groups);
    let is_by_itself = match groups.kind().is_any_block() {
        true => {
            let itself = groups.body().filter(|it| it.kind() == Kind::Lvar);
            !call.has_arguments() && itself.is_some_and(|it| it.name() == only_parameter(groups))
        }
        false => only(call.arguments()).is_some_and(|it| passes_method(it, "itself")),
    };
    (is_by_itself && call.kind().is_call() && call.is_method("group_by")).then_some(call)
}

/// Where `transform_values(&:count)` or `transform_values { |x| x.count }` ends
fn counted(node: Node<'_>) -> Option<Node<'_>> {
    let methods = ["count", "size", "length"];
    if let Some(argument) = node.first_argument() {
        let is_count = methods.iter().any(|name| passes_method(argument, name));
        return only(node.arguments()).filter(|_| is_count).map(|_| node);
    }
    let block = node.block_node()?;
    let count = block.body().filter(|it| it.kind() == Kind::Send)?;
    let group = count.receiver().filter(|it| it.kind() == Kind::Lvar)?;
    let is_count = methods.contains(&count.method_name()?) && !count.has_arguments();
    (is_count && group.name() == only_parameter(block)).then_some(block)
}
