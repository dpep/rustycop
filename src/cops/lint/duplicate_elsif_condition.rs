//! Adapted from RuboCop's `lint/duplicate_elsif_condition.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/DuplicateElsifCondition", |_config| {
        Ok(DuplicateElsifCondition)
    })
}

struct DuplicateElsifCondition;

impl Cop for DuplicateElsifCondition {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::If])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let mut conditions: Vec<Node<'a>> = Vec::new();
        let mut next = Some(node);
        while let Some(node) = next.filter(|it| it.is_if() || it.is_elsif()) {
            if let Some(condition) = node.condition() {
                if conditions.iter().any(|before| before.same_code(condition)) {
                    cx.offense(condition, "Duplicate `elsif` condition detected.");
                }
                conditions.push(condition);
            }
            next = node.else_branch();
        }
    }
}
