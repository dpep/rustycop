//! Adapted from RuboCop's `style/mixin_grouping.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::util::is_space;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/MixinGrouping", |config| {
        let styles = [("separated", true), ("grouped", false)];
        Ok(MixinGrouping {
            separates: EnforcedStyle::new(config, &styles)?.chosen(),
        })
    })
}

struct MixinGrouping {
    separates: bool,
}

impl Cop for MixinGrouping {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Class, Kind::Module])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let body = node.children().find(|it| it.kind() == Kind::Begin);
        for call in macros(body.unwrap_or(node)) {
            let is_mixin = matches!(call.method_name(), Some("extend" | "include" | "prepend"));
            if !is_mixin || !call.has_arguments() {
                continue;
            }
            match self.separates {
                true => check_separated(call, cx),
                false => check_grouped(call, cx),
            }
        }
    }
}

fn macros(node: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    let calls = node.children().filter(|it| it.kind() == Kind::Send);
    calls.filter(|call| call.is_macro())
}

fn check_separated<'a>(call: Node<'a>, cx: &mut Cx<'a>) {
    if call.arguments().count() == 1 {
        return;
    }
    let message = format!("Put `{}` mixins in separate statements.", name(call));
    cx.offense_with_fix(call, message, |fixer, cx| {
        let mut modules: Vec<&str> = call.arguments().map(Node::source).collect();
        modules.reverse();
        let indentation = " ".repeat(cx.column(call.span().start) as usize);
        let calls: Vec<String> = modules
            .iter()
            .map(|module| mixin(call, module, call.is_parenthesized()))
            .collect();
        fixer.replace(call, calls.join(&format!("\n{indentation}")));
    });
}

fn check_grouped<'a>(call: Node<'a>, cx: &mut Cx<'a>) {
    let Some(parent) = call.parent() else {
        return;
    };
    let mixins: Vec<Node<'a>> = macros(parent)
        .filter(|it| it.method_name() == call.method_name())
        .collect();
    if mixins.len() == 1 {
        return;
    }
    let message = format!("Put `{}` mixins in a single statement.", name(call));
    cx.offense_with_fix(call, message, |fixer, cx| {
        if call.same_code(mixins[0]) {
            let modules = mixins.iter().rev().flat_map(|mixin| mixin.arguments());
            let modules: Vec<&str> = modules.map(Node::source).collect();
            let is_parenthesized = mixins.iter().any(|mixin| mixin.is_parenthesized());
            fixer.replace(call, mixin(call, &modules.join(", "), is_parenthesized));
            return;
        }
        let at = mixins.iter().position(|mixin| mixin.same_code(call));
        let previous = at.map_or(mixins[0], |at| mixins[at - 1]).span();
        let between = Span::new(previous.end, call.span().start);
        let is_blank = previous.end <= call.span().start && cx.text(between).chars().all(is_space);
        fixer.replace(
            if is_blank {
                between.to(call.span())
            } else {
                call.span()
            },
            "",
        );
    });
}

fn name(call: Node<'_>) -> &str {
    call.method_name().unwrap_or_default()
}

fn mixin(call: Node<'_>, modules: &str, is_parenthesized: bool) -> String {
    match is_parenthesized {
        true => format!("{}({modules})", name(call)),
        false => format!("{} {modules}", name(call)),
    }
}
