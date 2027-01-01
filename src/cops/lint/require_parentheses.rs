//! Adapted from RuboCop's `lint/require_parentheses.rb` (MIT, Copyright (c) Bozhidar
//! Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/RequireParentheses", |_| Ok(RequireParentheses))
}

const MESSAGE: &str = "Use parentheses in the method call to avoid confusion about precedence.";

struct RequireParentheses;

impl Cop for RequireParentheses {
    // The arguments that matter, of which there are fewer than calls.
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::If, Kind::And, Kind::Or])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(call) = node.parent().filter(|parent| parent.kind().is_call()) else {
            return;
        };
        let Some(first) = call.first_argument().filter(|_| !call.is_parenthesized()) else {
            return;
        };
        if node.is_ternary() {
            let and_or = |node: &Node<'_>| matches!(node.kind(), Kind::And | Kind::Or);
            if let Some(condition) = node.condition().filter(and_or)
                && first.is(node)
                && !call.is_method("[]")
                && !call.is_assignment_method()
            {
                cx.offense(call.span().at_start().join(condition.span()), MESSAGE);
            }
        } else if node.kind() != Kind::If
            && call.is_predicate_method()
            && !first.is_ternary()
            && call.last_argument().is_some_and(|last| last.is(node))
        {
            cx.offense(call, MESSAGE);
        }
    }
}
