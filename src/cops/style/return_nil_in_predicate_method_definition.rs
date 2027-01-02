//! Adapted from RuboCop's `style/return_nil_in_predicate_method_definition.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::allowed_methods::AllowedMethods;
use crate::cops::support::allowed_pattern::AllowedPatterns;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/ReturnNilInPredicateMethodDefinition", |config| {
        Ok(ReturnNilInPredicateMethodDefinition {
            methods: AllowedMethods::new(config),
            patterns: AllowedPatterns::new(config)?,
        })
    })
}

struct ReturnNilInPredicateMethodDefinition {
    methods: AllowedMethods,
    patterns: AllowedPatterns,
}

impl Cop for ReturnNilInPredicateMethodDefinition {
    fn interests(&self) -> Interests {
        Interests::new().kinds(Kind::ANY_DEF)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(name) = node.method_name().filter(|name| name.ends_with('?')) else {
            return;
        };
        let Some(body) = node.body() else {
            return;
        };
        if self.methods.allow(name) || self.patterns.allow(name) {
            return;
        }
        for exit in body.descendants().filter(|it| returns_nil(*it)) {
            let is_operand = exit.parent().is_some_and(|it| {
                it.is_logical_operator() || it.kind() == Kind::If && it.is_ternary()
            });
            let replacement = if is_operand {
                "(return false)"
            } else {
                "return false"
            };
            report(exit, replacement, cx);
        }
        check_value(body, cx);
    }
}

/// `return` or `return nil`
fn returns_nil(node: Node<'_>) -> bool {
    let mut values = node.children();
    node.kind() == Kind::Return
        && values.next().is_none_or(|it| it.kind() == Kind::Nil)
        && values.next().is_none()
}

/// `handle_implicit_return_values`
fn check_value<'a>(node: Node<'a>, cx: &mut Cx<'a>) {
    let last = match node.kind() {
        Kind::Begin => node.children().last(),
        _ => Some(node),
    };
    match last {
        Some(last) if last.kind() == Kind::If => {
            for branch in [last.if_branch(), last.else_branch()].into_iter().flatten() {
                check_value(branch, cx);
            }
        }
        Some(last) if last.kind() == Kind::Nil => report(last, "false", cx),
        _ => {}
    }
}

fn report<'a>(node: Node<'a>, replacement: &str, cx: &mut Cx<'a>) {
    let message = "Return `false` instead of `nil` in predicate methods.";
    cx.offense_with_fix(node, message, |fixer, _| fixer.replace(node, replacement));
}
