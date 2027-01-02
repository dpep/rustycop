//! Adapted from RuboCop's `lint/float_comparison.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Literal, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/FloatComparison", |_config| Ok(FloatComparison))
}

struct FloatComparison;

impl Cop for FloatComparison {
    fn interests(&self) -> Interests {
        Interests::new()
            .calls(&["==", "!=", "eql?", "equal?"])
            .kinds(&[Kind::Case])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if node.kind() == Kind::Case {
            for condition in node.when_branches().flat_map(Node::conditions) {
                if is_float(condition) && !is_safe(condition) {
                    let message = "Avoid float literal comparisons in case statements \
                        as they are unreliable.";
                    cx.offense(condition, message);
                }
            }
            return;
        }
        let mut arguments = node.arguments();
        let (Some(right), None) = (arguments.next(), arguments.next()) else {
            return;
        };
        let left = node.receiver();
        if left.is_some_and(is_safe) || is_safe(right) {
            return;
        }
        if left.is_some_and(is_float) || is_float(right) {
            let what = if node.is_method("!=") {
                "inequality"
            } else {
                "equality"
            };
            let message = format!("Avoid {what} comparisons of floats as they are unreliable.");
            cx.offense(node, message);
        }
    }
}

fn is_float(node: Node<'_>) -> bool {
    match node.kind() {
        Kind::Float => true,
        Kind::Begin => node.first_child().is_some_and(is_float),
        Kind::Send => returns_float(node),
        _ => false,
    }
}

/// `float_send?`
fn returns_float(call: Node<'_>) -> bool {
    let method = call.method_name().unwrap_or_default();
    if call.is_arithmetic_operation() {
        return [call.receiver(), call.first_argument()]
            .into_iter()
            .flatten()
            .any(is_float);
    }
    if ["to_f", "Float", "fdiv"].contains(&method) {
        return true;
    }
    let Some(Literal::Float(number)) = call.receiver().and_then(Node::value) else {
        return false;
    };
    match method {
        "abs" | "magnitude" | "modulo" | "next_float" | "prev_float" | "quo" => true,
        "angle" | "arg" | "phase" => number < 0.0,
        "ceil" | "floor" | "round" | "truncate" => {
            match call.first_argument().and_then(Node::value) {
                Some(Literal::Int(digits)) => digits > 0,
                Some(Literal::BigInt(digits)) => !digits.starts_with('-'),
                _ => false,
            }
        }
        _ => false,
    }
}

/// `literal_safe?`: zero or `nil`.
fn is_safe(node: Node<'_>) -> bool {
    if node.kind() == Kind::Begin {
        return node.first_child().is_some_and(is_safe);
    }
    match node.value() {
        Some(Literal::Int(number)) => number == 0,
        Some(Literal::Float(number)) => number == 0.0,
        Some(Literal::Rational(number) | Literal::Complex(number)) => {
            !number.contains(|c: char| matches!(c, '1'..='9'))
        }
        _ => node.kind() == Kind::Nil,
    }
}
