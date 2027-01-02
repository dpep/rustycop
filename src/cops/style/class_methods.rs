//! Adapted from RuboCop's `style/class_methods.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/ClassMethods", |_config| Ok(ClassMethods))
}

struct ClassMethods;

impl Cop for ClassMethods {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Class, Kind::Module])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let (Some(name), Some(body)) = (node.identifier(), node.body()) else {
            return;
        };
        if body.kind() == Kind::Begin {
            body.children().for_each(|method| check(name, method, cx));
        } else {
            check(name, body, cx);
        }
    }
}

fn check<'a>(name: Node<'a>, method: Node<'a>, cx: &mut Cx<'a>) {
    if method.kind() != Kind::Defs {
        return;
    }
    let Some(receiver) = method.place(0).filter(|it| it.same_code(name)) else {
        return;
    };
    if let (Some(at), Some(method)) = (receiver.loc(Part::Name), method.method_name()) {
        let message = format!(
            "Use `self.{method}` instead of `{}.{method}`.",
            name.source()
        );
        cx.offense_with_fix(at, message, |fixer, _| fixer.replace(receiver, "self"));
    }
}
