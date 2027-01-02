//! Adapted from RuboCop's `style/bitwise_predicate.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::util::only;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Literal, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/BitwisePredicate", |_| Ok(BitwisePredicate)).min_ruby(2, 5)
}

struct BitwisePredicate;

impl Cop for BitwisePredicate {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["!=", "==", ">", ">=", "positive?", "zero?"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some((left, right)) = node.receiver().and_then(bit_operation) else {
            return;
        };
        let (left, right) = (left.source(), right.source());
        let Some(predicate) = predicate(node) else {
            return;
        };
        let flags = node.first_argument().map(Node::source);
        let prefer = match predicate == "allbits?" && flags == Some(left) {
            true => format!("{right}.allbits?({left})"),
            false => format!("{left}.{predicate}({right})"),
        };
        let message = format!("Replace with `{prefer}` for comparison with bit flags.");
        cx.offense_with_fix(node, message, |fixer, _| fixer.replace(node, prefer));
    }
}

/// The sides of `a & b` or `(a & b)`
fn bit_operation(node: Node<'_>) -> Option<(Node<'_>, Node<'_>)> {
    let call = match node.kind() {
        Kind::Begin => only(node.children())?,
        _ => node,
    };
    let right = only(call.arguments());
    let right = right.filter(|_| call.kind() == Kind::Send && call.is_method("&"))?;
    Some((call.receiver()?, right))
}

fn predicate(node: Node<'_>) -> Option<&'static str> {
    let method = node.method_name()?;
    let Some(first) = node.first_argument() else {
        return match method {
            "positive?" => Some("anybits?"),
            "zero?" => Some("nobits?"),
            _ => None,
        };
    };
    let value = only(node.arguments())?;
    let number = Some(first).filter(|it| it.kind() == Kind::Int);
    match (method, number.and_then(Node::value)) {
        (">" | "!=", Some(Literal::Int(0))) | (">=", Some(Literal::Int(1))) => Some("anybits?"),
        ("==", number) => {
            let wrapped = node.receiver().filter(|it| it.kind() == Kind::Begin);
            let has_all = wrapped
                .and_then(bit_operation)
                .is_some_and(|(left, right)| left.same_code(value) || right.same_code(value));
            match has_all {
                true => Some("allbits?"),
                false => (number == Some(Literal::Int(0))).then_some("nobits?"),
            }
        }
        _ => None,
    }
}
