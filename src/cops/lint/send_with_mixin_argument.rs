//! Adapted from RuboCop's `lint/send_with_mixin_argument.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/SendWithMixinArgument", |_config| {
        Ok(SendWithMixinArgument)
    })
}

struct SendWithMixinArgument;

impl Cop for SendWithMixinArgument {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["send", "public_send", "__send__"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let is_module = |it: Node<'_>| it.is_any(&[Kind::SelfRef, Kind::Const]);
        let mut modules = node.arguments();
        let Some(method) = modules
            .next()
            .filter(|_| node.receiver().is_none_or(is_module))
        else {
            return;
        };
        let method = match method.kind() {
            Kind::Str => method.str_value(),
            Kind::Sym => method.name(),
            _ => None,
        };
        let Some(method @ ("include" | "prepend" | "extend")) = method else {
            return;
        };
        let modules: Vec<Node<'_>> = modules.collect();
        if modules.is_empty() || modules.iter().any(|it| it.kind() != Kind::Const) {
            return;
        }
        let Some(selector) = node.selector() else {
            return;
        };
        let modules: Vec<&str> = modules.iter().map(|it| it.source()).collect();
        let modules = modules.join(", ");
        let at = Span::new(selector.start, node.span().end);
        let message = format!("Use `{method} {modules}` instead of `{}`.", cx.text(at));
        cx.offense_with_fix(at, message, |fixer, _| {
            fixer.replace(
                at,
                match is_statement(node) {
                    true => format!("{method} {modules}"),
                    false => format!("{method}({modules})"),
                },
            );
        });
    }
}

fn is_statement(node: Node<'_>) -> bool {
    use Kind::*;
    let Some(parent) = node.parent() else {
        return true;
    };
    let is = |it: Option<Node<'_>>| it.is_some_and(|it| it.is(node));
    match parent.kind() {
        Begin | Kwbegin => true,
        Class | Module | Sclass | Block | Numblock | Itblock => is(parent.body()),
        Def | Defs => is(parent.body()) && !parent.is_endless(),
        If => !parent.is_ternary() && !is(parent.condition()),
        _ => false,
    }
}
