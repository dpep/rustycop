//! Adapted from RuboCop's `style/or_assignment.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

const ASSIGNMENTS: [Kind; 4] = [Kind::Lvasgn, Kind::Ivasgn, Kind::Cvasgn, Kind::Gvasgn];
const VARIABLES: [Kind; 4] = [Kind::Lvar, Kind::Ivar, Kind::Cvar, Kind::Gvar];

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/OrAssignment", |_config| Ok(OrAssignment))
}

struct OrAssignment;

impl Cop for OrAssignment {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::If])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(name) = variable(node.place(0)) else {
            return;
        };
        let (at, default) = match (node.place(1), node.place(2)) {
            (None, Some(assignment))
                if assignment.is_any(&ASSIGNMENTS) && assignment.name() == Some(name) =>
            {
                (node, assignment.rhs())
            }
            (then, Some(other)) if other.kind() != Kind::If && variable(then) == Some(name) => {
                let assignment = node.parent().filter(|it| it.is_any(&ASSIGNMENTS));
                match assignment.filter(|it| it.name() == Some(name)) {
                    Some(assignment) => (assignment, node.else_branch()),
                    None => return,
                }
            }
            _ => return,
        };
        let Some(default) = default else {
            return;
        };
        let message = "Use the double pipe equals operator `||=` instead.";
        cx.offense_with_fix(at, message, |fixer, _| {
            fixer.replace(at, format!("{name} ||= {}", default.source()));
        });
    }
}

fn variable(node: Option<Node<'_>>) -> Option<&str> {
    node.filter(|it| it.is_any(&VARIABLES))?.name()
}
