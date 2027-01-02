//! Adapted from RuboCop's `lint/useless_constant_scoping.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Literal, Node, NodeId};
use std::collections::HashMap;

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/UselessConstantScoping", |_| {
        Ok(UselessConstantScoping)
    })
}

struct UselessConstantScoping;

impl Cop for UselessConstantScoping {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Casgn])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(parent) = node.parent() else { return };
        let scopes = &mut cx.state::<Scopes>().0;
        let scope = scopes
            .entry(parent.id())
            .or_insert_with(|| Scope::of(parent));
        let (is_private, declared) = (scope.is_private(node), scope.declaration(node));
        if !is_private {
            return;
        }
        match declared {
            Some(Declared::Here) => return,
            Some(Declared::Unknown) => {
                return cx.hand_over("`private_constant` with something that isn't a plain name");
            }
            None => {}
        }
        if !node.rhs().is_some_and(Node::is_class_constructor) {
            let message = "Useless `private` access modifier for constant scope.";
            cx.offense(node, message);
        }
    }
}

/// What decides on the constants of a class, or wherever they are side by side.
#[derive(Default)]
struct Scopes(HashMap<NodeId, Scope>);

#[derive(Default)]
struct Scope {
    /// Access modifiers, in order, and whether each is `private`.
    modifiers: Vec<(NodeId, bool)>,
    /// The places of a name in `private_constant`, in order.
    declared: HashMap<String, Vec<NodeId>>,
    /// What else is there that may stand for a name.
    unknown: Vec<NodeId>,
}

enum Declared {
    Here,
    Unknown,
}

impl Scope {
    fn of(parent: Node<'_>) -> Self {
        use Kind::*;
        let mut scope = Self::default();
        for child in parent.children() {
            if child.is_bare_access_modifier() {
                scope
                    .modifiers
                    .push((child.id(), child.is_command("private")));
            }
            if child.kind() != Send || !child.is_command("private_constant") {
                continue;
            }
            for constant in child.arguments() {
                match (constant.kind(), constant.value()) {
                    (Str | Sym, Some(Literal::Str(name))) => {
                        let places = scope.declared.entry(name.to_owned()).or_default();
                        places.push(constant.id());
                    }
                    (Dstr | Xstr | Int | Float | Rational | Complex, _) => {
                        scope.unknown.push(constant.id());
                    }
                    _ => {}
                }
            }
        }
        scope
    }

    fn is_private(&self, constant: Node<'_>) -> bool {
        let before = self
            .modifiers
            .partition_point(|(id, _)| *id < constant.id());
        before > 0 && self.modifiers[before - 1].1
    }

    /// What comes first below the constant.
    fn declaration(&self, constant: Node<'_>) -> Option<Declared> {
        let first = |places: &[NodeId]| {
            let at = places.partition_point(|id| *id < constant.id());
            places.get(at).copied()
        };
        let places = constant.name().and_then(|name| self.declared.get(name));
        match (places.and_then(|it| first(it)), first(&self.unknown)) {
            (Some(name), Some(unknown)) if unknown < name => Some(Declared::Unknown),
            (Some(_), _) => Some(Declared::Here),
            (None, unknown) => unknown.map(|_| Declared::Unknown),
        }
    }
}
