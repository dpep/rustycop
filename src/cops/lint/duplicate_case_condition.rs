//! Adapted from RuboCop's `lint/duplicate_case_condition.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::duplication::repeated;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/DuplicateCaseCondition", |_config| {
        Ok(DuplicateCaseCondition)
    })
}

struct DuplicateCaseCondition;

impl Cop for DuplicateCaseCondition {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Case])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        for condition in repeated(node.when_branches().flat_map(Node::conditions)) {
            cx.offense(condition, "Duplicate `when` condition detected.");
        }
    }
}
