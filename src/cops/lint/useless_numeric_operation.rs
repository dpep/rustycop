//! Adapted from RuboCop's `lint/useless_numeric_operation.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::heredoc::is_or_comment_in;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Literal, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/UselessNumericOperation", |_| {
        Ok(UselessNumericOperation)
    })
}

struct UselessNumericOperation;

impl Cop for UselessNumericOperation {
    fn interests(&self) -> Interests {
        Interests::new()
            .kinds(&[Kind::OpAsgn])
            .calls(&["+", "-", "*", "/", "**"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let is_assignment = node.kind() == Kind::OpAsgn;
        let (variable, operator, number) = if is_assignment {
            (node.lhs(), node.operator(), node.rhs())
        } else {
            let mut arguments = node.arguments();
            let number = arguments.next().filter(|_| arguments.is_empty());
            (node.receiver(), node.method_name(), number)
        };
        let (Some(number), Some(operator)) = (number, operator) else {
            return;
        };
        let is_useless = match number.value() {
            Some(Literal::Int(0)) => matches!(operator, "+" | "-"),
            Some(Literal::Int(1)) => matches!(operator, "*" | "/" | "**"),
            _ => false,
        };
        let Some(variable) = variable.filter(|it| is_useless && is_plain(*it)) else {
            return;
        };
        let has_string = |it: Node<'_>| it.is_literal();
        if node.is_multiline() && variable.descendants().any(has_string) {
            cx.hand_over("a string before the constant of a useless operation on several lines");
            return;
        }
        let message = "Do not apply inconsequential numeric operations to variables.";
        cx.offense_with_fix(node, message, |fixer, cx| {
            if is_or_comment_in(cx, node.span()) {
                return;
            }
            let name = variable.source();
            let code = match is_assignment {
                true => format!("{name} = {name}"),
                false => name.to_owned(),
            };
            fixer.replace(node, code);
        });
    }
}

/// A variable or constant, or a target that is one
fn is_plain(node: Node<'_>) -> bool {
    use Kind::*;
    match node.kind() {
        Lvar | Ivar | Cvar | Gvar | Const | Casgn | Lvasgn | Ivasgn | Cvasgn | Gvasgn => true,
        Send => node.first_child().is_none(),
        _ => false,
    }
}
