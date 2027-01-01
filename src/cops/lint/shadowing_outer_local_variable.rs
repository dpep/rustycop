//! Adapted from RuboCop's `lint/shadowing_outer_local_variable.rb` (MIT, Copyright (c)
//! Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Variable};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/ShadowingOuterLocalVariable", |_| {
        Ok(ShadowingOuterLocalVariable)
    })
}

struct ShadowingOuterLocalVariable;

impl Cop for ShadowingOuterLocalVariable {
    fn interests(&self) -> Interests {
        Interests::new()
    }

    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        for variable in cx.scopes().flat_map(|scope| scope.variables()) {
            let Some(outer) = variable.shadows() else {
                continue;
            };
            if variable.should_be_unused() || is_ractor(variable.scope().node()) {
                continue;
            }
            let scope = variable.scope().node();
            let declares_outer = |node: Node<'_>| node.same_code(outer.declaration());
            if scope.ancestors().any(declares_outer) || are_in_different_branches(variable, outer) {
                continue;
            }
            let message = format!("Shadowing outer local variable - `{}`.", variable.name());
            cx.offense(variable.declaration(), message);
        }
    }
}

fn is_ractor(block: Node<'_>) -> bool {
    let call = block.send_node().filter(|_| block.kind() == Kind::Block);
    call.is_some_and(|call| {
        call.kind() == Kind::Send
            && call.is_method("new")
            && call
                .receiver()
                .is_some_and(|on| on.is_global_const("Ractor"))
    })
}

// RuboCop compares nodes by structure, so a condition that reads the same counts as the
// same one.
fn are_in_different_branches(variable: Variable<'_>, outer: Variable<'_>) -> bool {
    let scope = variable.scope().node();
    if are_in_different_patterns(scope, outer.declaration()) {
        return true;
    }
    let around = match scope.parent() {
        Some(parent) if parent.kind() == Kind::When => parent.parent(),
        // A file that is one block: RuboCop's cop fails there.
        None => return true,
        parent => parent,
    };
    let is_conditional = |node: &Node<'_>| node.kind().is_conditional();
    let Some(around) = around else { return false };
    if !is_conditional(&around) && !around.ancestors().any(|node| is_conditional(&node)) {
        return false;
    }
    let Some(condition) = outer.declaration().ancestors().find(is_conditional) else {
        return false;
    };
    around.same_code(condition)
        || (condition.kind() == Kind::If
            && condition
                .else_branch()
                .is_some_and(|branch| around.same_code(branch)))
}

fn are_in_different_patterns(a: Node<'_>, b: Node<'_>) -> bool {
    fn branch(node: Node<'_>) -> Option<Node<'_>> {
        let mut around = node.ancestors();
        around.find(|node| node.kind() == Kind::InPattern)
    }
    let (Some(a), Some(b)) = (branch(a), branch(b)) else {
        return false;
    };
    let same_case = || match (a.parent(), b.parent()) {
        (Some(a), Some(b)) => a.same_code(b),
        _ => false,
    };
    !a.same_code(b) && same_case()
}
