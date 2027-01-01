//! Adapted from RuboCop's `style/redundant_assignment.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/RedundantAssignment", |_config| {
        Ok(RedundantAssignment)
    })
}

struct RedundantAssignment;

impl Cop for RedundantAssignment {
    fn interests(&self) -> Interests {
        Interests::new().kinds(Kind::ANY_DEF)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        check(node.body(), cx);
    }
}

/// `check_branch`
fn check<'a>(node: Option<Node<'a>>, cx: &mut Cx<'a>) {
    let Some(node) = node else {
        return;
    };
    match node.kind() {
        Kind::Case | Kind::CaseMatch => {
            for branch in node.branches() {
                check(branch, cx);
            }
        }
        Kind::If if !node.is_modifier_form() && !node.is_ternary() => {
            check(node.if_branch(), cx);
            check(node.else_branch(), cx);
        }
        Kind::Rescue | Kind::Resbody => {
            for child in node.children() {
                check(Some(child), cx);
            }
        }
        Kind::Ensure => check(node.ensure_branch(), cx),
        Kind::Begin | Kind::Kwbegin => {
            let last = node.children().last();
            match last.and_then(|last| Some((assignment_before(last)?, last))) {
                Some((assignment, last)) => report(assignment, last, cx),
                None => check(last, cx),
            }
        }
        _ => {}
    }
}

/// `a = b` before a last `a`.
fn assignment_before(last: Node<'_>) -> Option<Node<'_>> {
    if last.kind() != Kind::Lvar {
        return None;
    }
    let before = last.left_sibling()?;
    (before.kind() == Kind::Lvasgn && before.name() == last.name() && before.rhs().is_some())
        .then_some(before)
}

fn report<'a>(assignment: Node<'a>, last: Node<'a>, cx: &mut Cx<'a>) {
    let message = "Redundant assignment before returning detected.";
    cx.offense_with_fix(assignment, message, |fixer, cx| {
        let mut lines = assignment.first_line()..=last.first_line();
        if lines.any(|line| cx.comment_on_line(line).is_some()) {
            return;
        }
        if let Some(value) = assignment.rhs() {
            fixer.replace(assignment, value.source());
            fixer.remove(last);
        }
    });
}
