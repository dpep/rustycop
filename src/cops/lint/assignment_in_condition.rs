//! Adapted from RuboCop's `lint/assignment_in_condition.rb` and
//! `mixin/safe_assignment.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

const ASSIGNMENTS: [Kind; 6] = [
    Kind::Lvasgn,
    Kind::Ivasgn,
    Kind::Cvasgn,
    Kind::Gvasgn,
    Kind::Casgn,
    Kind::Masgn,
];

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/AssignmentInCondition", |config| {
        let allows_safe = config.is_on("AllowSafeAssignment");
        Ok(AssignmentInCondition { allows_safe })
    })
}

struct AssignmentInCondition {
    /// In parentheses.
    allows_safe: bool,
}

impl Cop for AssignmentInCondition {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::If, Kind::While, Kind::Until])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if let Some(condition) = node.condition() {
            self.check(condition, cx);
        }
    }
}

impl AssignmentInCondition {
    fn check<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let kind = node.kind();
        if kind.is_any_block() || kind == Kind::Defined {
            return;
        }
        if kind == Kind::Begin && self.is_skipped(node) {
            return;
        }
        if kind.is_call() && !node.is_assignment_method() {
            return;
        }
        if kind.is_call() || node.is_any(&ASSIGNMENTS) {
            self.report(node, cx);
        }
        for child in node.children() {
            self.check(child, cx);
        }
    }

    /// Whether it is `()`, or an assignment that is meant to be one.
    fn is_skipped(&self, begin: Node<'_>) -> bool {
        let Some(first) = begin.first_child() else {
            return true;
        };
        self.allows_safe
            && first.right_sibling().is_none()
            && (first.is_any(&ASSIGNMENTS) || first.is_setter_method())
    }

    fn report<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(operator) = node.loc(Part::Operator) else {
            return;
        };
        let parent = node.parent().filter(|parent| parent.kind() == Kind::Begin);
        if parent.is_some_and(|parent| parent.child(1).is_some()) {
            return;
        }
        let message = if self.allows_safe {
            "Use `==` if you meant to do a comparison or wrap the expression in parentheses to \
             indicate you meant to assign in a condition."
        } else {
            "Use `==` if you meant to do a comparison or move the assignment up out of the condition."
        };
        cx.offense_with_fix(operator, message, |fixer, _| {
            if self.allows_safe {
                fixer.wrap(node, "(", ")");
            }
        });
    }
}
