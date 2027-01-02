//! Adapted from RuboCop's `lint/useless_constant_scoping.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Literal, Node};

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
        let modifiers = node
            .left_siblings()
            .filter(|it| it.is_bare_access_modifier());
        if !modifiers.last().is_some_and(|it| it.is_command("private")) {
            return;
        }
        let declarations = node.right_siblings();
        let declarations =
            declarations.filter(|it| it.kind() == Kind::Send && it.is_command("private_constant"));
        for constant in declarations.flat_map(Node::arguments) {
            match constant.kind() {
                Kind::Str | Kind::Sym => {}
                Kind::Dstr
                | Kind::Xstr
                | Kind::Int
                | Kind::Float
                | Kind::Rational
                | Kind::Complex => {
                    cx.hand_over("`private_constant` with something that isn't a plain name");
                    return;
                }
                _ => continue,
            }
            if constant.value() == node.name().map(Literal::Str) {
                return;
            }
        }
        if !node.rhs().is_some_and(Node::is_class_constructor) {
            let message = "Useless `private` access modifier for constant scope.";
            cx.offense(node, message);
        }
    }
}
