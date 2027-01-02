//! Adapted from RuboCop's `lint/literal_assignment_in_condition.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/LiteralAssignmentInCondition", |_| {
        Ok(LiteralAssignmentInCondition)
    })
}

struct LiteralAssignmentInCondition;

impl Cop for LiteralAssignmentInCondition {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::If, Kind::While, Kind::Until])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if let Some(condition) = node.condition() {
            check(condition, cx);
        }
    }
}

fn check<'a>(node: Node<'a>, cx: &mut Cx<'a>) {
    if node.is_any(Kind::EQUALS_ASGN)
        && let (Some(operator), Some(value)) = (node.loc(Part::Operator), node.rhs())
        && is_literal(value)
    {
        let message = format!(
            "Don't use literal assignment `= {}` in conditional, should be `==` or non-literal \
             operand.",
            value.source()
        );
        cx.offense(operator.join(value.span()), message);
    }
    let body = match node.kind() {
        kind if kind.is_any_block() || kind.is_any_def() => node.body(),
        _ => None,
    };
    for child in node.children() {
        // RuboCop compares code: a call like its block's body isn't looked at either.
        if !body.is_some_and(|body| body.same_code(child)) {
            check(child, cx);
        }
    }
}

/// `all_literals?`
fn is_literal(node: Node<'_>) -> bool {
    match node.kind() {
        Kind::Dstr | Kind::Xstr => false,
        Kind::Array => node.children().all(is_literal),
        Kind::Hash => {
            let mut parts = node.pairs().flat_map(Node::children);
            parts.all(is_literal)
        }
        _ => node.is_literal(),
    }
}
