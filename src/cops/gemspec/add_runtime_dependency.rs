//! Adapted from RuboCop's `gemspec/add_runtime_dependency.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Gemspec/AddRuntimeDependency", |_| Ok(AddRuntimeDependency))
}

struct AddRuntimeDependency;

impl Cop for AddRuntimeDependency {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["add_runtime_dependency"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let is_declaration = node.receiver().is_some() && node.has_arguments();
        let Some(name) = node.selector().filter(|_| is_declaration) else {
            return;
        };
        let message = "Use `add_dependency` instead of `add_runtime_dependency`.";
        cx.offense_with_fix(name, message, |fixer, _| {
            fixer.replace(name, "add_dependency")
        });
    }
}
