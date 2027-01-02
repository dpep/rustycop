//! Adapted from RuboCop's `lint/return_in_void_context.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/ReturnInVoidContext", |_config| {
        Ok(ReturnInVoidContext)
    })
}

struct ReturnInVoidContext;

impl Cop for ReturnInVoidContext {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Return])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let (Some(_), Some(keyword)) = (node.first_child(), node.loc(Part::Keyword)) else {
            return;
        };
        let Some(method) = node.ancestors().find(|it| it.kind().is_any_def()) else {
            return;
        };
        let is_initializer = method.kind() == Kind::Def && method.is_method("initialize");
        let name = method.method_name().unwrap_or_default();
        let has_scope = |it: Node<'_>| {
            it.kind().is_any_block() && it.method_name().is_some_and(|name| SCOPES.contains(&name))
        };
        if (is_initializer || method.is_assignment_method()) && !node.ancestors().any(has_scope) {
            cx.offense(keyword, format!("Do not return a value in `{name}`."));
        }
    }
}

const SCOPES: [&str; 3] = ["lambda", "define_method", "define_singleton_method"];
