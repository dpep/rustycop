//! Adapted from RuboCop's `style/even_odd.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::parentheses::inside_parentheses;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Literal, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/EvenOdd", |_config| Ok(EvenOdd))
}

struct EvenOdd;

impl Cop for EvenOdd {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["==", "!="])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let rest = node
            .first_argument()
            .filter(|_| node.arguments().count() == 1);
        let is_odd = match rest.and_then(Node::value) {
            Some(Literal::Int(rest @ (0 | 1))) => (rest == 1) == node.is_method("=="),
            _ => return,
        };
        let receiver = match node.receiver() {
            Some(receiver) => inside_parentheses(receiver).or(Some(receiver)),
            None => None,
        };
        let halved = receiver.filter(|it| {
            let by = it.first_argument().and_then(Node::value);
            it.kind() == Kind::Send
                && it.is_method("%")
                && it.arguments().count() == 1
                && matches!(by, Some(Literal::Int(2)))
        });
        let Some(number) = halved.and_then(Node::receiver) else {
            return;
        };
        let method = if is_odd { "odd" } else { "even" };
        let message = format!("Replace with `Integer#{method}?`.");
        cx.offense_with_fix(node, message, |fixer, _| {
            let is_operation = number.kind() == Kind::Send
                && number.is_operator_method()
                && !number.is_method("[]");
            let source = number.source();
            fixer.replace(
                node,
                match is_operation {
                    true => format!("({source}).{method}?"),
                    false => format!("{source}.{method}?"),
                },
            );
        });
    }
}
