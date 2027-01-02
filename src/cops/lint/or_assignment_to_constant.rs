//! Adapted from RuboCop's `lint/or_assignment_to_constant.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/OrAssignmentToConstant", |_| {
        Ok(OrAssignmentToConstant)
    })
}

struct OrAssignmentToConstant;

impl Cop for OrAssignmentToConstant {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::OrAsgn])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if node.lhs().is_none_or(|it| it.kind() != Kind::Casgn) {
            return;
        }
        let Some(operator) = node.loc(Part::Operator) else {
            return;
        };
        let message = "Avoid using or-assignment with constants.";
        cx.offense_with_fix(operator, message, |fixer, _| {
            if !node.ancestors().any(|it| it.kind().is_any_def()) {
                fixer.replace(operator, "=");
            }
        });
    }
}
