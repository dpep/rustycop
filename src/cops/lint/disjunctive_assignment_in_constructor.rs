//! Adapted from RuboCop's `lint/disjunctive_assignment_in_constructor.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/DisjunctiveAssignmentInConstructor", |_config| {
        Ok(DisjunctiveAssignmentInConstructor)
    })
}

struct DisjunctiveAssignmentInConstructor;

impl Cop for DisjunctiveAssignmentInConstructor {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Def])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(body) = node.body().filter(|_| node.is_method("initialize")) else {
            return;
        };
        let lines = match body.kind() {
            Kind::Begin => body.children().collect(),
            _ => vec![body],
        };
        for line in lines.iter().take_while(|line| line.kind() == Kind::OrAsgn) {
            let is_ivar = line.lhs().is_some_and(|it| it.kind() == Kind::Ivasgn);
            if let Some(operator) = line.loc(Part::Operator).filter(|_| is_ivar) {
                let message = "Unnecessary disjunctive assignment. Use plain assignment.";
                cx.offense_with_fix(operator, message, |fixer, _| fixer.replace(operator, "="));
            }
        }
    }
}
