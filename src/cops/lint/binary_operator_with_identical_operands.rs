//! Adapted from RuboCop's `lint/binary_operator_with_identical_operands.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/BinaryOperatorWithIdenticalOperands", |_config| {
        Ok(BinaryOperatorWithIdenticalOperands)
    })
}

struct BinaryOperatorWithIdenticalOperands;

impl Cop for BinaryOperatorWithIdenticalOperands {
    fn interests(&self) -> Interests {
        Interests::new()
            .kinds(&[Kind::And, Kind::Or])
            .sends(&OPERATORS)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let (left, right, operator) = match node.kind() {
            Kind::And | Kind::Or => (node.lhs(), node.rhs(), node.operator()),
            _ if !node.is_binary_operation() => return,
            _ => (node.receiver(), node.first_argument(), node.method_name()),
        };
        let (Some(left), Some(right), Some(operator)) = (left, right, operator) else {
            return;
        };
        if left.same_code(right) {
            let message = format!("Binary operator `{operator}` has identical operands.");
            cx.offense(node, message);
        }
    }
}

const OPERATORS: [&str; 11] = [
    "==", "!=", "===", "<=>", "=~", ">", ">=", "<", "<=", "|", "^",
];
