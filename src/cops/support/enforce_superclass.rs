//! Classes that should have the application's own superclass: rubocop-rails' `EnforceSuperclass`.
//!
//! Adapted from its `mixin/enforce_superclass.rb` (MIT, Copyright (c) 2012-26 Bozhidar Batsov).

use crate::plugin::{Interests, Kind, Node};

/// The superclass: RuboCop starts from classes and calls of `new`, which are more.
pub fn interests() -> Interests {
    Interests::new().consts(&["Base"])
}

/// Whether `base` is the `Base` of this `module`, and the superclass of a class other than `superclass`.
pub fn is_base_of_another(base: Node<'_>, module: &str, superclass: &str) -> bool {
    if !base
        .namespace()
        .is_some_and(|it| it.is_global_const(module))
    {
        return false;
    }
    let Some(parent) = base.parent() else {
        return false;
    };
    match parent.kind() {
        Kind::Class => {
            let name = parent.identifier().and_then(Node::name);
            parent.parent_class().is_some_and(|it| it.is(base)) && name != Some(superclass)
        }
        Kind::Send => is_new_class(parent) && !is_assigned_to(parent, superclass),
        _ => false,
    }
}

/// `Class.new(one)`
fn is_new_class(call: Node<'_>) -> bool {
    let on_class = |on: Node<'_>| on.is_global_const("Class");
    call.is_method("new") && call.receiver().is_some_and(on_class) && call.arguments().count() == 1
}

fn is_assigned_to(call: Node<'_>, name: &str) -> bool {
    let value = match call.parent() {
        Some(block) if block.kind() == Kind::Block => block,
        _ => call,
    };
    value.parent().is_some_and(|assignment| {
        let is_global = |scope: Node<'_>| scope.kind() == Kind::Cbase;
        assignment.kind() == Kind::Casgn
            && assignment.name() == Some(name)
            && assignment.namespace().is_none_or(is_global)
    })
}
