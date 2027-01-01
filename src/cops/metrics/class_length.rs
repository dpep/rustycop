//! Adapted from RuboCop's `metrics/class_length.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::code_length::CodeLength;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Metrics/ClassLength", |config| {
        Ok(ClassLength(CodeLength::new(config)?))
    })
}

struct ClassLength(CodeLength);

impl Cop for ClassLength {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Class, Kind::Sclass, Kind::Casgn])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let class = match node.kind() {
            Kind::Sclass if node.ancestors().any(|around| around.kind() == Kind::Class) => None,
            Kind::Casgn => {
                assigned_value(node).filter(|&value| is_class(value) && value.body().is_some())
            }
            _ => Some(node),
        };
        if let Some(class) = class {
            self.0.check(class, class, "Class", cx);
        }
    }
}

/// What `A = b`, `A ||= b` or `A, c = b` assigns.
fn assigned_value(node: Node<'_>) -> Option<Node<'_>> {
    if let Some(value) = node.rhs() {
        return Some(value);
    }
    let parent = node.parent()?;
    if parent.is_assignment() {
        return parent.rhs();
    }
    let around = parent.parent()?;
    (around.kind() == Kind::Masgn)
        .then(|| around.rhs())
        .flatten()
}

fn is_class(node: Node<'_>) -> bool {
    match node.kind() {
        Kind::Class | Kind::Sclass => true,
        kind if kind.is_any_block() => node.send_node().is_some_and(|call| {
            let on = |name| call.receiver().is_some_and(|on| on.is_global_const(name));
            call.kind() == Kind::Send && call.is_method("new") && (on("Struct") || on("Class"))
        }),
        _ => false,
    }
}
