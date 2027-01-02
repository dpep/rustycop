//! Adapted from RuboCop's `lint/multiple_comparison.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/MultipleComparison", |_config| Ok(MultipleComparison))
}

struct MultipleComparison;

impl Cop for MultipleComparison {
    fn interests(&self) -> Interests {
        Interests::new().sends(&COMPARISONS)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let is_comparison = |it: &Node<'_>| {
            it.kind() == Kind::Send
                && it
                    .method_name()
                    .is_some_and(|name| COMPARISONS.contains(&name))
                && it.arguments().count() == 1
        };
        let first = node.receiver().filter(is_comparison);
        let Some(center) = first.and_then(Node::first_argument) else {
            return;
        };
        let is_set_operation = center.kind() == Kind::Send
            && center
                .method_name()
                .is_some_and(|name| ["&", "|", "^"].contains(&name));
        if node.arguments().count() != 1 || is_set_operation {
            return;
        }
        let message = "Use the `&&` operator to compare multiple values.";
        cx.offense_with_fix(node, message, |fixer, _| {
            fixer.replace(center, format!("{0} && {0}", center.source()));
        });
    }
}

const COMPARISONS: [&str; 4] = ["<", ">", "<=", ">="];
