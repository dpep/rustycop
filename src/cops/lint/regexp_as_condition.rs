//! Adapted from RuboCop's `lint/regexp_as_condition.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::ignored_node::{ignore_node, is_part_of_ignored_node};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/RegexpAsCondition", |_config| Ok(RegexpAsCondition))
}

struct RegexpAsCondition;

impl Cop for RegexpAsCondition {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::MatchCurrentLine])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if !node.ancestors().any(|it| it.kind().is_conditional())
            || is_part_of_ignored_node(cx, node)
        {
            return;
        }
        let message = "Do not use regexp literal as a condition. \
            The regexp literal matches `$_` implicitly.";
        cx.offense_with_fix(node, message, |fixer, _| {
            let regexp = node.source();
            let negation = node
                .parent()
                .filter(|it| it.kind() == Kind::Send && it.is_method("!"));
            match negation {
                Some(negation) => fixer.replace(negation, format!("!({regexp} =~ $_)")),
                None => fixer.replace(node, format!("{regexp} =~ $_")),
            }
        });
        ignore_node(cx, node);
    }
}
