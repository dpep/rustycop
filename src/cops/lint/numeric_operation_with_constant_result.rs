//! Adapted from RuboCop's `lint/numeric_operation_with_constant_result.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::util::only;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Literal, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/NumericOperationWithConstantResult", |_| {
        Ok(NumericOperationWithConstantResult)
    })
}

struct NumericOperationWithConstantResult;

impl Cop for NumericOperationWithConstantResult {
    fn interests(&self) -> Interests {
        Interests::new()
            .sends(&["*", "/", "**"])
            .kinds(&[Kind::OpAsgn])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let (left, operator, right) = match node.kind() {
            Kind::OpAsgn => {
                let target = node.lhs().filter(|it| it.kind() == Kind::Lvasgn);
                (target.and_then(Node::name), node.operator(), node.rhs())
            }
            _ => (
                node.receiver().and_then(bare_call),
                node.method_name(),
                only(node.arguments()),
            ),
        };
        let (Some(left), Some(operator), Some(right)) = (left, operator, right) else {
            return;
        };
        let is_same = || match node.kind() {
            Kind::OpAsgn => right.kind() == Kind::Lvar && right.name() == Some(left),
            _ => bare_call(right) == Some(left),
        };
        let is_zero = right.kind() == Kind::Int && right.value() == Some(Literal::Int(0));
        let result = match operator {
            "*" if is_zero => "0",
            "**" if is_zero => "1",
            "/" if is_same() => "1",
            _ => return,
        };
        let message = "Numeric operation with a constant result detected.";
        cx.offense_with_fix(node, message, |fixer, _| match node.kind() {
            Kind::OpAsgn => fixer.replace(node, format!("{left} = {result}")),
            _ => fixer.replace(node, result),
        });
    }
}

/// The name in a call that is nothing but that
fn bare_call(node: Node<'_>) -> Option<&str> {
    let is_bare = node.kind().is_call() && node.receiver().is_none() && !node.has_arguments();
    node.method_name().filter(|_| is_bare)
}
