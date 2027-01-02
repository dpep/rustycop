//! Adapted from RuboCop's `style/redundant_freeze.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::frozen_string_literal::FrozenStringLiteral;
use crate::cops::support::parentheses::inside_parentheses;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/RedundantFreeze", |config| {
        let frozen = FrozenStringLiteral::new(config);
        let has_frozen_ranges = config.target_ruby() >= (3, 0);
        Ok(RedundantFreeze {
            frozen,
            has_frozen_ranges,
        })
    })
}

struct RedundantFreeze {
    frozen: FrozenStringLiteral,
    has_frozen_ranges: bool,
}

impl Cop for RedundantFreeze {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["freeze"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(receiver) = node.receiver() else {
            return;
        };
        if !self.is_immutable(receiver, cx) && !returns_immutable(receiver) {
            return;
        }
        let (Some(dot), Some(selector)) = (node.loc(Part::Dot), node.selector()) else {
            return;
        };
        let message = "Do not freeze immutable objects, as freezing them has no effect.";
        cx.offense_with_fix(node, message, |fixer, _| fixer.remove(dot.to(selector)));
    }
}

impl RedundantFreeze {
    /// `immutable_literal?`
    fn is_immutable(&self, node: Node<'_>, cx: &mut Cx<'_>) -> bool {
        let inside = node.first_child().filter(|_| node.kind() == Kind::Begin);
        let node = inside.unwrap_or(node);
        node.is_literal() && !node.kind().is_mutable_literal()
            || self.frozen.is_frozen(node, cx)
            || self.has_frozen_ranges && node.is_any(&[Kind::Regexp, Kind::Irange, Kind::Erange])
    }
}

/// `operation_produces_immutable_object?`
fn returns_immutable(node: Node<'_>) -> bool {
    let counts = |call: Node<'_>| {
        call.kind() == Kind::Send && matches!(call.method_name(), Some("count" | "length" | "size"))
    };
    if node.kind() != Kind::Begin {
        return counts(node.send_node().unwrap_or(node));
    }
    let operation = inside_parentheses(node)
        .filter(|it| it.kind() == Kind::Send && it.arguments().count() == 1);
    let Some(operation) = operation else {
        return false;
    };
    let is_number =
        |it: Option<Node<'_>>| it.is_some_and(|it| it.is_any(&[Kind::Int, Kind::Float]));
    let (left, right) = (operation.receiver(), operation.first_argument());
    operation.is_comparison_method()
        || is_number(left) && (is_arithmetic(operation) || operation.is_method("<<"))
        || is_number(right) && is_arithmetic(operation) && left.is_some_and(is_numeric)
}

fn is_numeric(node: Node<'_>) -> bool {
    match node.kind() {
        Kind::Int | Kind::Float => true,
        Kind::Begin => inside_parentheses(node).is_some_and(is_numeric),
        Kind::Send => {
            is_arithmetic(node)
                && node.arguments().count() == 1
                && node.receiver().is_some_and(is_numeric)
                && node.first_argument().is_some_and(is_numeric)
        }
        _ => false,
    }
}

fn is_arithmetic(call: Node<'_>) -> bool {
    matches!(call.method_name(), Some("+" | "-" | "*" | "**" | "/" | "%"))
}
