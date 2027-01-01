//! Adapted from RuboCop's `style/self_assignment.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

const OPERATORS: [&str; 11] = ["+", "-", "*", "**", "/", "%", "^", "<<", ">>", "|", "&"];

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/SelfAssignment", |_| Ok(SelfAssignment))
}

struct SelfAssignment;

impl Cop for SelfAssignment {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Lvasgn, Kind::Ivasgn, Kind::Cvasgn])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let (Some(assigned), Some(equals)) = (node.rhs(), node.loc(Part::Operator)) else {
            return;
        };
        let only_child = |node: &Node<'a>| {
            let child = node.first_child().filter(|_| node.kind() == Kind::Begin);
            child.filter(|child| child.right_sibling().is_none())
        };
        let value = std::iter::successors(Some(assigned), only_child);
        let value = value.last().unwrap_or(assigned);
        let (on, operator, other) = match value.kind() {
            Kind::Send => {
                let name = value.method_name().unwrap_or_default();
                let mut arguments = value.arguments();
                let (Some(other), None) = (arguments.next(), arguments.next()) else {
                    return;
                };
                if !OPERATORS.contains(&name) {
                    return;
                }
                (value.receiver(), name, other)
            }
            Kind::And | Kind::Or if value.is_logical_operator() => {
                let (Some(operator), Some(other)) = (value.operator(), value.rhs()) else {
                    return;
                };
                (value.lhs(), operator, other)
            }
            _ => return,
        };
        let variable = match node.kind() {
            Kind::Lvasgn => Kind::Lvar,
            Kind::Ivasgn => Kind::Ivar,
            _ => Kind::Cvar,
        };
        if !on.is_some_and(|on| on.kind() == variable && on.name() == node.name()) {
            return;
        }
        let message = format!("Use self-assignment shorthand `{operator}=`.");
        cx.offense_with_fix(node, message, |fixer, _| {
            fixer.insert_before(equals, operator);
            fixer.replace(assigned, other.source());
        });
    }
}
