//! Adapted from RuboCop's `lint/non_deterministic_require_order.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/NonDeterministicRequireOrder", |_config| {
        Ok(NonDeterministicRequireOrder)
    })
    .max_ruby(2, 7)
}

struct NonDeterministicRequireOrder;

const MESSAGE: &str = "Sort files before requiring them.";

impl Cop for NonDeterministicRequireOrder {
    fn interests(&self) -> Interests {
        Interests::new()
            .blocks_of(&["glob", "each"])
            .kinds(&[Kind::BlockPass])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if node.kind() == Kind::BlockPass {
            check_block_pass(node, cx);
            return;
        }
        let (Some(call), Some(body)) = (node.send_node(), node.body()) else {
            return;
        };
        if !is_glob(call) && !is_each(call) {
            return;
        }
        let requires = match node.kind() {
            Kind::Block => {
                let mut parameters = node.arguments();
                let only = parameters.next().filter(|_| parameters.next().is_none());
                let name = only
                    .filter(|it| it.kind() == Kind::Arg)
                    .and_then(Node::name);
                name.is_some_and(|name| requires(body, |it| it == name))
            }
            Kind::Numblock => requires(body, is_numbered),
            _ => false,
        };
        if requires {
            cx.offense_with_fix(call, MESSAGE, |fixer, _| {
                let files = call.receiver().filter(|_| !is_glob(call)).unwrap_or(call);
                fixer.replace(call, format!("{}.sort.each", files.source()));
            });
        }
    }
}

fn check_block_pass<'a>(node: Node<'a>, cx: &mut Cx<'a>) {
    let Some(call) = node.parent().filter(|_| is_require_method(node)) else {
        return;
    };
    let is_glob = is_glob(call);
    if !is_glob && !(is_each(call) && call.arguments().count() == 1) {
        return;
    }
    let before = node.left_sibling().filter(|_| call.arguments().count() > 1);
    if is_glob && before.is_none() {
        cx.hand_over("RuboCop fails on a `Dir.glob` with only a block");
        return;
    }
    cx.offense_with_fix(call, MESSAGE, |fixer, _| match before.filter(|_| is_glob) {
        Some(before) => {
            fixer.remove(Span::new(before.span().end, node.span().end));
            fixer.insert_after(call, format!(".sort.each({})", node.source()));
        }
        None => {
            if let Some(name) = call.selector() {
                fixer.replace(name, "sort.each");
            }
        }
    });
}

/// `Dir.glob`
fn is_glob(call: Node<'_>) -> bool {
    call.kind() == Kind::Send && call.is_method("glob") && is_on_dir(call)
}

fn is_on_dir(call: Node<'_>) -> bool {
    call.receiver().is_some_and(|it| it.is_global_const("Dir"))
}

/// `Dir[].each`, with or without a block.
fn is_each(call: Node<'_>) -> bool {
    let is_listing = |it: Node<'_>| it.kind() == Kind::Send && it.is_method("[]") && is_on_dir(it);
    let has_arguments = call.arguments().any(|it| it.kind() != Kind::BlockPass);
    call.kind() == Kind::Send
        && call.is_method("each")
        && !has_arguments
        && call
            .receiver()
            .is_some_and(|it| is_glob(it) || is_listing(it))
}

/// `&method(:require)`
fn is_require_method(block_pass: Node<'_>) -> bool {
    let Some(call) = block_pass.first_child() else {
        return false;
    };
    let mut arguments = call.arguments();
    call.kind() == Kind::Send
        && call.is_command("method")
        && arguments.next().is_some_and(|it| {
            it.kind() == Kind::Sym && matches!(it.name(), Some("require" | "require_relative"))
        })
        && arguments.next().is_none()
}

fn requires(body: Node<'_>, is_file: impl Fn(&str) -> bool) -> bool {
    body.each_node().any(|call| {
        let mut arguments = call.arguments();
        call.kind() == Kind::Send
            && (call.is_command("require") || call.is_command("require_relative"))
            && arguments
                .next()
                .is_some_and(|it| it.kind() == Kind::Lvar && it.name().is_some_and(&is_file))
            && arguments.next().is_none()
    })
}

fn is_numbered(name: &str) -> bool {
    matches!(name.as_bytes(), [b'_', b'1'..=b'9'])
}
