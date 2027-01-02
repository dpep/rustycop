//! Adapted from RuboCop's `lint/identity_comparison.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::directive_comment::is_disabled_in;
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
            id.filter(|id| {
                id.kind() == Kind::Send && id.is_method("object_id") && !id.has_arguments()
            })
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
        let (Some(left), Some(right)) = (left.receiver(), right.receiver()) else {
            // RuboCop's cop gives up while it corrects, which it doesn't on a disabled line.
            if is_disabled_in(node, "Lint/IdentityComparison", cx) {
                cx.offense(node, message);
            }
            return;
        };
        cx.offense_with_fix(node, message, |fixer, _| {
            fixer.replace(
                node,
                format!("{bang}{}.equal?({})", left.source(), right.source()),
            );
        });
    }
}
