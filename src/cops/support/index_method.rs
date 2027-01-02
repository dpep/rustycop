//! Blocks that build a hash with a key for each element: rubocop-rails' `IndexMethod`.
//!
//! Adapted from its `mixin/index_method.rb` and `rails/index_by.rb` (MIT, Copyright (c) 2012-26
//! Bozhidar Batsov).

use super::hash_transform_method::{all, mentions};
use super::ignored_node::{ignore_node, is_part_of_ignored_node};
use crate::plugin::{Cx, Interests, Kind, Literal, Node, Part, Slot, Span};

/// How the hash is built.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Form {
    EachWithObject,
    /// `a.to_h { }`
    ToH,
    /// `a.map { }.to_h`
    MapToH,
    /// `Hash[a.map { }]`
    HashBrackets,
}

struct Match<'a> {
    form: Form,
    /// What to report.
    node: Node<'a>,
    key: Node<'a>,
    /// The element's name, or `None` for `_1`.
    element: Option<&'a str>,
}

pub fn interests() -> Interests {
    Interests::new().blocks_of(&["each_with_object", "to_h", "map", "collect"])
}

/// `has_to_h_block` from Ruby 2.6 on.
pub fn check<'a>(block: Node<'a>, has_to_h_block: bool, cx: &mut Cx<'a>) {
    let Some(found) = find(block).filter(|it| it.form != Form::ToH || has_to_h_block) else {
        return;
    };
    let Match {
        form,
        node,
        key,
        element,
    } = found;
    if key.kind() == Kind::Lvar && element.is_some() && key.name() == element {
        return;
    }
    let over = match form {
        Form::EachWithObject => "each_with_object",
        Form::ToH => "to_h { ... }",
        Form::MapToH => "map { ... }.to_h",
        Form::HashBrackets => "Hash[map { ... }]",
    };
    let message = format!("Prefer `index_by` over `{over}`.");
    cx.offense_with_fix(node, message, |fixer, cx| {
        if is_part_of_ignored_node(cx, node) {
            return;
        }
        let (Some(call), Some(body)) = (block.send_node(), block.body()) else {
            return;
        };
        let Some(selector) = call.selector() else {
            return;
        };
        let (leading, trailing) = match form {
            Form::HashBrackets => {
                let receiver = node.receiver().map_or("", Node::source);
                (receiver.len() as u32 + 1, 1)
            }
            Form::MapToH if !node.has_block() => (0, node.span().end - block.span().end),
            _ => (0, 0),
        };
        fixer.remove_leading(node, leading);
        fixer.remove_trailing(node, trailing);
        let end = call.loc(Part::End).unwrap_or(selector).end;
        fixer.replace(Span::new(selector.start, end), "index_by");
        if let (Some(args), Some(element)) = (block.args(), element) {
            fixer.replace(args, format!("|{element}|"));
        }
        let is_bare = key.kind() == Kind::Hash && !key.has_braces();
        let source = match is_bare {
            true => format!("{{ {} }}", key.source()),
            false => key.source().to_owned(),
        };
        fixer.replace(body, source);
    });
    ignore_node(cx, node);
}

fn find(block: Node<'_>) -> Option<Match<'_>> {
    let call = block.send_node().filter(|call| call.kind().is_call())?;
    let (form, node) = match call.method_name()? {
        "each_with_object" => return find_with_memo(block, call),
        _ if call.has_arguments() => return None,
        "to_h" => (Form::ToH, block),
        "map" | "collect" => around_map(block)?,
        _ => return None,
    };
    let is_one = |slot| matches!(slot, Slot::Value(Literal::Int(1)));
    let element = match block.kind() {
        Kind::Block => {
            let [element] = all(block.arguments())?;
            Some(element.name().filter(|_| element.kind() == Kind::Arg)?)
        }
        Kind::Numblock if block.slots().any(is_one) => None,
        Kind::Itblock => Some("it"),
        _ => return None,
    };
    let body = block.body().filter(|body| body.kind() == Kind::Array)?;
    let [key, value] = all(body.children())?;
    let is_element = value.kind() == Kind::Lvar && value.name() == element.or(Some("_1"));
    is_element.then_some(Match {
        form,
        node,
        key,
        element,
    })
}

/// What makes a hash of the pairs that `map` returns.
fn around_map(block: Node<'_>) -> Option<(Form, Node<'_>)> {
    let outer = block.parent().filter(|outer| outer.kind().is_call())?;
    let on = outer.receiver()?;
    if on.is(block) {
        return (outer.is_method("to_h") && !outer.has_arguments())
            .then_some((Form::MapToH, outer));
    }
    let is_hash = outer.kind() == Kind::Send
        && on.is_global_const("Hash")
        && outer.is_method("[]")
        && outer.arguments().count() == 1;
    is_hash.then_some((Form::HashBrackets, outer))
}

/// `a.each_with_object({}) { |element, memo| memo[key] = element }`
fn find_with_memo<'a>(block: Node<'a>, call: Node<'a>) -> Option<Match<'a>> {
    let [of] = all(call.arguments())?;
    if block.kind() != Kind::Block || of.kind() != Kind::Hash || of.first_child().is_some() {
        return None;
    }
    let [element, memo] = all(block.arguments())?;
    if element.kind() != Kind::Arg || memo.kind() != Kind::Arg {
        return None;
    }
    let body = block
        .body()
        .filter(|body| body.kind().is_call() && body.is_method("[]="))?;
    let is_variable =
        |node: Node<'_>, of: Node<'_>| node.kind() == Kind::Lvar && node.name() == of.name();
    let [key, value] = all(body.arguments())?;
    if !is_variable(body.receiver()?, memo)
        || !is_variable(value, element)
        || mentions(key, memo.name()?)
    {
        return None;
    }
    let element = element.name();
    Some(Match {
        form: Form::EachWithObject,
        node: block,
        key,
        element,
    })
}
