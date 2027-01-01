//! Adapted from RuboCop's `lint/shadowed_argument.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Value, Variable};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/ShadowedArgument", |config| {
        let ignores = config.get("IgnoreImplicitReferences");
        Ok(ShadowedArgument {
            ignores_implicit_references: ignores.is_some_and(Value::is_truthy),
        })
    })
}

struct ShadowedArgument {
    ignores_implicit_references: bool,
}

impl Cop for ShadowedArgument {
    fn interests(&self) -> Interests {
        Interests::new()
    }

    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        for variable in cx.scopes().flat_map(|scope| scope.variables()) {
            if variable.assignments().len() == 0
                || !variable.is_referenced()
                || !(variable.is_method_argument() || variable.is_block_argument())
                || variable.is_block_local()
            {
                continue;
            }
            let Some((assignment, is_first)) = assignment_without_use(variable) else {
                continue;
            };
            if self.is_read_before(variable, assignment) {
                continue;
            }
            let at = if is_first {
                assignment
            } else {
                variable.declaration()
            };
            let message = format!(
                "Argument `{}` was shadowed by a local variable before it was used.",
                variable.name()
            );
            cx.offense(at, message);
        }
    }
}

/// The first assignment that always runs and doesn't read the argument, and whether no
/// other may have come before it.
fn assignment_without_use<'a>(argument: Variable<'a>) -> Option<(Node<'a>, bool)> {
    let mut is_first = true;
    for assignment in argument.assignments() {
        let node = assignment.outer_node().unwrap_or(assignment.node());
        if Kind::SHORTHAND_ASGN.contains(&node.kind()) {
            is_first = false;
            continue;
        }
        let name = Some(argument.name());
        let mut nodes = node.each_node();
        if nodes.any(|node| node.kind() == Kind::Lvar && node.name() == name) {
            continue;
        }
        if is_conditional(node, argument.scope().node()) {
            is_first = false;
            continue;
        }
        return Some((assignment.node(), is_first));
    }
    None
}

/// It is in code that may not run, or not right away.
fn is_conditional(node: Node<'_>, scope: Node<'_>) -> bool {
    let mut around = node.ancestors().take_while(|node| !node.is(scope));
    around.any(|node| {
        node.kind().is_conditional() || matches!(node.kind(), Kind::Block | Kind::Rescue)
    })
}

impl ShadowedArgument {
    fn is_read_before(&self, argument: Variable<'_>, assignment: Node<'_>) -> bool {
        let reads_assigned = |node: Node<'_>| {
            let mut values = argument.assignments().flat_map(|a| a.references());
            values.any(|reader| reader.span() == node.span())
        };
        argument.references().any(|reference| {
            let node = reference.node();
            if !reference.is_explicit() {
                if self.ignores_implicit_references {
                    return true;
                }
            } else if reads_assigned(node) {
                return false;
            }
            let node = match node.parent() {
                Some(parent) if parent.kind() == Kind::Masgn => parent,
                _ => node,
            };
            node.span().start <= assignment.span().start
        })
    }
}
