//! Adapted from RuboCop's `style/unless_logical_operators.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/UnlessLogicalOperators", |config| {
        let styles = [
            ("forbid_mixed_logical_operators", false),
            ("forbid_logical_operators", true),
        ];
        let forbids_all = EnforcedStyle::new(config, &styles)?.chosen();
        Ok(UnlessLogicalOperators { forbids_all })
    })
}

struct UnlessLogicalOperators {
    forbids_all: bool,
}

impl Cop for UnlessLogicalOperators {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::If])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(condition) = node.condition().filter(|_| node.is_unless()) else {
            return;
        };
        if !self.forbids_all && is_mixed(condition) {
            cx.offense(node, "Do not use mixed logical operators in an `unless`.");
        } else if self.forbids_all && matches!(condition.kind(), Kind::And | Kind::Or) {
            cx.offense(node, "Do not use any logical operator in an `unless`.");
        }
    }
}

/// `mixed_logical_operator?`: `&&` with `||`, or one of them with its word
fn is_mixed(condition: Node<'_>) -> bool {
    let uses = |operator| {
        let mut nodes = condition.each_node();
        nodes.any(|it| matches!(it.kind(), Kind::And | Kind::Or) && it.operator() == Some(operator))
    };
    let other = match condition.kind() {
        Kind::And => Some(Kind::Or),
        Kind::Or => Some(Kind::And),
        _ => None,
    };
    other.is_some_and(|other| condition.descendants().any(|it| it.kind() == other))
        || (uses("&&") && uses("and"))
        || (uses("||") && uses("or"))
}
