//! Adapted from RuboCop's `lint/identity_comparison.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/IdentityComparison", |_config| Ok(IdentityComparison))
}

struct IdentityComparison;

impl Cop for IdentityComparison {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["==", "!="])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let of_id = |id: Option<Node<'a>>| {
            let is_id = |id: &Node<'_>| {
                id.kind() == Kind::Send && id.is_method("object_id") && !id.has_arguments()
            };
            id.filter(is_id)?.receiver()
        };
        let sides = (of_id(node.receiver()), of_id(node.first_argument()));
        let (Some(left), Some(right)) = sides else {
            return;
        };
        if node.arguments().count() != 1 {
            return;
        }
        let method = node.method_name().unwrap_or_default();
        let bang = if method == "==" { "" } else { "!" };
        let message =
            format!("Use `{bang}equal?` instead of `{method}` when comparing `object_id`.");
        cx.offense_with_fix(node, message, |fixer, _| {
            fixer.replace(
                node,
                format!("{bang}{}.equal?({})", left.source(), right.source()),
            );
        });
    }
}
