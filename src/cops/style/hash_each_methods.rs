//! Adapted from RuboCop's `style/hash_each_methods.rb` (MIT, Copyright (c) Bozhidar
//! Batsov).

use crate::cops::support::allowed_receivers::AllowedReceivers;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/HashEachMethods", |config| {
        Ok(HashEachMethods {
            receivers: AllowedReceivers::new(config),
        })
    })
}

struct HashEachMethods {
    receivers: AllowedReceivers,
}

impl Cop for HashEachMethods {
    fn interests(&self) -> Interests {
        Interests::new()
            .blocks_of(&["each"])
            .kinds(&[Kind::BlockPass])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let call = match node.kind() {
            Kind::BlockPass => node.parent(),
            _ => node.send_node(),
        };
        let Some(call) = call.filter(|call| call.kind().is_call() && call.is_method("each")) else {
            return;
        };
        if node.kind() == Kind::BlockPass {
            let is_symbol = node
                .first_child()
                .is_some_and(|sym| sym.kind() == Kind::Sym);
            if is_symbol && call.arguments().count() == 1 {
                self.check_keys_or_values(call, cx);
            }
        } else if can_be_hash(node, call)
            && !(!call.has_arguments() && self.check_keys_or_values(call, cx))
        {
            check_unused_arguments(node, call, cx);
        }
    }
}

/// What `each` is called on, as far as the code shows, and it stays as it is.
fn can_be_hash(block: Node<'_>, call: Node<'_>) -> bool {
    let Some(receiver) = call.receiver() else {
        return false;
    };
    let makes_array = matches!(
        receiver.method_name(),
        Some("assoc" | "chunk" | "flatten" | "rassoc" | "sort" | "sort_by" | "to_a")
    );
    if makes_array && (receiver.kind().is_call() || receiver.kind().is_any_block()) {
        return false;
    }
    let mut root = receiver;
    while let Some(receiver) = root.receiver() {
        root = receiver;
    }
    let is_change = |node: Node<'_>| {
        node.kind() == Kind::Send
            && node.is_method("[]=")
            && node.receiver().is_some_and(|on| on.same_code(root))
    };
    (!root.is_literal() || root.kind() == Kind::Hash) && !block.each_node().any(is_change)
}

impl HashEachMethods {
    /// `a.keys.each`. Returns whether that is what it is.
    fn check_keys_or_values<'a>(&self, each: Node<'a>, cx: &mut Cx<'a>) -> bool {
        let Some(all) = each
            .receiver()
            .filter(|all| all.kind().is_call() && !all.has_arguments())
        else {
            return false;
        };
        let prefer = match all.method_name() {
            Some("keys") => "each_key",
            Some("values") => "each_value",
            _ => return false,
        };
        let (Some(hash), Some(first), Some(last), Some(dot)) = (
            all.receiver(),
            all.selector(),
            each.selector(),
            each.loc(Part::Dot),
        ) else {
            return false;
        };
        if self.receivers.allow(hash) {
            return false;
        }
        let at = first.to(last);
        let has_block_pass = each.has_arguments();
        let end = if has_block_pass {
            last.end
        } else {
            each.span().end
        };
        let message = format!(
            "Use `{prefer}` instead of `{}`.",
            cx.text(Span::new(first.start, end))
        );
        cx.offense_with_fix(at, message, |fixer, cx| {
            if has_block_pass {
                fixer.replace(at, prefer);
            } else {
                fixer.replace(each, format!("{}{}{prefer}", hash.source(), cx.text(dot)));
            }
        });
        true
    }
}

/// One of `|key, value|` is never read.
fn check_unused_arguments<'a>(block: Node<'a>, each: Node<'a>, cx: &mut Cx<'a>) {
    let mut arguments = block.arguments();
    let (Some(key), Some(value), None) = (arguments.next(), arguments.next(), arguments.next())
    else {
        return;
    };
    let Some(body) = block.body().filter(|_| !each.has_arguments()) else {
        return;
    };
    let (prefer, unused, at) = match (is_unused(key, body), is_unused(value, body)) {
        (false, true) => {
            let at = Span::new(key.span().end, value.span().end);
            ("each_key", value, at)
        }
        (true, false) => {
            let at = Span::new(key.span().start, value.span().start);
            ("each_value", key, at)
        }
        _ => return,
    };
    let message = format!(
        "Use `{prefer}` instead of `each` and remove the unused `{}` block argument.",
        unused.source()
    );
    cx.offense_with_fix(block, message, |fixer, _| {
        if let Some(selector) = each.selector() {
            fixer.replace(selector, prefer);
            fixer.remove(at);
        }
    });
}

/// A body that is nothing but the variable doesn't count as reading it.
fn is_unused(argument: Node<'_>, body: Node<'_>) -> bool {
    let is_read = |argument: Node<'_>| {
        let name = argument.source();
        let name = name.strip_prefix('*').unwrap_or(name);
        let mut nodes = body.descendants();
        nodes.any(|node| node.kind() == Kind::Lvar && node.source() == name)
    };
    if argument.kind() == Kind::Mlhs {
        let mut arguments = argument.descendants();
        return !arguments
            .any(|node| matches!(node.kind(), Kind::Arg | Kind::Restarg) && is_read(node));
    }
    !is_read(argument)
}
