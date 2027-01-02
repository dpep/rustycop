//! Blocks that build a hash with other keys, or other values, from a hash: RuboCop's
//! `HashTransformMethod`.
//!
//! Adapted from RuboCop's `mixin/hash_transform_method.rb`,
//! `mixin/hash_transform_method/autocorrection.rb`, `style/hash_transform_keys.rb` and
//! `style/hash_transform_values.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cx, Interests, Kind, Node, Part, Slot, Span};

/// What the block changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transform {
    Keys,
    Values,
}

/// How the hash is built.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Form {
    EachWithObject,
    /// `Hash[a.map { }]`
    HashBrackets,
    /// `a.map { }.to_h`
    MapToH,
    /// `a.to_h { }`
    ToH,
}

struct Match<'a> {
    form: Form,
    /// What to report.
    node: Node<'a>,
    /// The parameter that the block changes.
    changed: &'a str,
    /// What it becomes.
    new: Node<'a>,
    /// The `lvar` of the other parameter.
    kept: Node<'a>,
}

pub fn interests() -> Interests {
    Interests::new().blocks_of(&["each_with_object", "map", "collect", "to_h"])
}

/// `has_to_h_block` from Ruby 2.6 on.
pub fn check<'a>(block: Node<'a>, transform: Transform, has_to_h_block: bool, cx: &mut Cx<'a>) {
    let Some(found) = find(block, transform, has_to_h_block) else {
        return;
    };
    let Match { new, changed, .. } = found;
    let is_changed = |node: Node<'_>| node.kind() == Kind::Lvar && node.source() == changed;
    if (new.kind() == Kind::Lvar && new.name() == Some(changed))
        || new.descendants().any(|node| node.same_code(found.kept))
        || !new.descendants().any(is_changed)
        || new.kind() == Kind::Splat
    {
        return;
    }
    let method = match transform {
        Transform::Keys => "transform_keys",
        Transform::Values => "transform_values",
    };
    let form = match found.form {
        Form::EachWithObject => "each_with_object",
        Form::HashBrackets => "Hash[_.map {...}]",
        Form::MapToH => "map {...}.to_h",
        Form::ToH => "to_h {...}",
    };
    let message = format!("Prefer `{method}` over `{form}`.");
    cx.offense_with_fix(found.node, message, |fixer, _| {
        let (Some(call), Some(args), Some(body)) = (block.send_node(), block.args(), block.body())
        else {
            return;
        };
        let (leading, trailing) = match found.form {
            Form::HashBrackets => ("Hash[".len() as u32, 1),
            Form::MapToH
                if found
                    .node
                    .block_node()
                    .is_none_or(|b| b.kind() != Kind::Block) =>
            {
                (0, found.node.span().end - block.span().end)
            }
            _ => (0, 0),
        };
        fixer.remove_leading(found.node, leading);
        fixer.remove_trailing(found.node, trailing);

        let Some(selector) = call.selector() else {
            return;
        };
        let end = call.loc(Part::End).unwrap_or(selector).end;
        fixer.replace(Span::new(selector.start, end), method);
        fixer.replace(args, format!("|{changed}|"));
        let mut source = new.source().to_owned();
        if new.kind() == Kind::Hash && !new.has_braces() {
            source = format!("{{ {source} }}");
        }
        fixer.replace(body, source);
    });
}

fn find(block: Node<'_>, transform: Transform, has_to_h_block: bool) -> Option<Match<'_>> {
    let call = block.send_node().filter(|_| block.kind() == Kind::Block)?;
    if !call.kind().is_call() || !call.receiver().is_some_and(is_hash) {
        return None;
    }
    let (form, node) = match call.method_name()? {
        "each_with_object" => (Form::EachWithObject, block),
        "to_h" if has_to_h_block => (Form::ToH, block),
        "map" | "collect" => {
            let outer = block.parent().filter(|outer| outer.kind().is_call())?;
            let form = match outer.receiver() {
                Some(on) if on.is(block) && outer.is_method("to_h") && !outer.has_arguments() => {
                    Form::MapToH
                }
                Some(on)
                    if outer.kind() == Kind::Send
                        && on.is_global_const("Hash")
                        && outer.is_method("[]")
                        && outer.arguments().count() == 1 =>
                {
                    Form::HashBrackets
                }
                _ => return None,
            };
            (form, outer)
        }
        _ => return None,
    };
    let (pair, memo): ([Node<'_>; 2], _) = if form == Form::EachWithObject {
        let [of] = all(call.arguments())?;
        let [pair, memo] = all(block.arguments())?;
        let memo = memo.name().filter(|_| memo.kind() == Kind::Arg)?;
        if !is_empty_hash(of) || pair.kind() != Kind::Mlhs {
            return None;
        }
        (all(pair.children())?, Some(memo))
    } else {
        if call.has_arguments() {
            return None;
        }
        (all(block.arguments())?, None)
    };
    if pair.iter().any(|arg| arg.kind() != Kind::Arg) {
        return None;
    }
    let body = block.body()?;
    let built: [Node<'_>; 2] = match memo {
        Some(memo) => {
            let on = body.receiver().filter(|_| body.kind().is_call())?;
            if on.kind() != Kind::Lvar || on.name() != Some(memo) || !body.is_method("[]=") {
                return None;
            }
            all(body.arguments())?
        }
        None if body.kind() == Kind::Array => all(body.children())?,
        None => return None,
    };
    let (changed, other) = match transform {
        Transform::Keys => (0, 1),
        Transform::Values => (1, 0),
    };
    let (new, kept) = (built[changed], built[other]);
    if kept.kind() != Kind::Lvar
        || kept.name() != pair[other].name()
        || memo.is_some_and(|memo| mentions(new, memo))
    {
        return None;
    }
    Some(Match {
        form,
        node,
        changed: pair[changed].name()?,
        new,
        kept,
    })
}

/// The nodes, if there are as many.
pub fn all<'a, const N: usize>(mut nodes: impl Iterator<Item = Node<'a>>) -> Option<[Node<'a>; N]> {
    let first: Vec<Node<'a>> = nodes.by_ref().take(N).collect();
    first.try_into().ok().filter(|_| nodes.next().is_none())
}

/// The name is anywhere in the code: as a variable, method or symbol.
pub fn mentions(node: Node<'_>, name: &str) -> bool {
    let is_name = |slot: Slot<'_>| matches!(slot, Slot::Name(other) if other == name);
    node.each_node().any(|node| node.slots().any(is_name))
}

fn is_empty_hash(node: Node<'_>) -> bool {
    node.kind() == Kind::Hash && node.first_child().is_none()
}

/// `hash_receiver?`: as far as the code shows, it is a hash.
fn is_hash(node: Node<'_>) -> bool {
    if node.kind() == Kind::Hash {
        return true;
    }
    if node.kind() == Kind::Send {
        return matches!(
            node.method_name(),
            Some(
                "to_h" | "to_hash" | "merge" | "merge!" | "update" | "invert" | "except" | "tally"
            )
        );
    }
    let Some(call) = node.send_node().filter(|call| call.kind() == Kind::Send) else {
        return false;
    };
    match call.method_name() {
        Some(
            "group_by" | "to_h" | "tally" | "transform_keys" | "transform_keys!"
            | "transform_values" | "transform_values!",
        ) => !call.has_arguments(),
        Some("each_with_object") => all(call.arguments()).is_some_and(|[of]| is_empty_hash(of)),
        _ => false,
    }
}
