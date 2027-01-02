//! Adapted from RuboCop's `lint/ambiguous_range.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/AmbiguousRange", |config| {
        Ok(AmbiguousRange {
            wraps_chains: config.is_on("RequireParenthesesForMethodChains"),
        })
    })
}

struct AmbiguousRange {
    wraps_chains: bool,
}

impl Cop for AmbiguousRange {
    fn interests(&self) -> Interests {
        Interests::new().kinds(Kind::RANGE)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let boundaries = [node.range_begin(), node.range_end()];
        for boundary in boundaries.into_iter().flatten() {
            if !self.is_clear(boundary) {
                let message = "Wrap complex range boundaries with parentheses to avoid ambiguity.";
                cx.offense_with_fix(boundary, message, |fixer, _| {
                    fixer.wrap(boundary, "(", ")");
                });
            }
        }
    }
}

impl AmbiguousRange {
    /// `acceptable?`
    fn is_clear(&self, boundary: Node<'_>) -> bool {
        match boundary.kind() {
            Kind::Begin | Kind::Const | Kind::SelfRef => true,
            Kind::Send | Kind::Csend => {
                is_rational(boundary) || self.is_clear_call(boundary, boundary.receiver())
            }
            _ => boundary.is_literal() || boundary.is_any(Kind::VARIABLE),
        }
    }

    fn is_clear_call(&self, call: Node<'_>, receiver: Option<Node<'_>>) -> bool {
        call.is_unary_operation()
            || !receiver.is_some_and(|it| it.kind().is_basic_literal())
                && (!call.is_operator_method() || call.is_method("[]"))
                && (!self.wraps_chains || receiver.is_none())
    }
}

/// `1/3r`
fn is_rational(node: Node<'_>) -> bool {
    let is = |it: Option<Node<'_>>, kind| it.is_some_and(|it| it.kind() == kind);
    node.kind() == Kind::Send
        && node.is_method("/")
        && is(node.receiver(), Kind::Int)
        && is(node.first_argument(), Kind::Rational)
}
