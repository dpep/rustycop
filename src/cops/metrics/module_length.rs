//! Adapted from RuboCop's `metrics/module_length.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::code_length::CodeLength;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Metrics/ModuleLength", |config| {
        Ok(ModuleLength(CodeLength::new(config)?))
    })
}

struct ModuleLength(CodeLength);

impl Cop for ModuleLength {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Module, Kind::Casgn])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if node.kind() == Kind::Module {
            self.0.check(node, node, "Module", cx);
        } else if node.namespace().is_none()
            && node.rhs().is_some_and(is_module)
            && let Some(name) = node.loc(Part::Name)
        {
            self.0.check(node, name, "Module", cx);
        }
    }
}

/// `Module.new { }`
fn is_module(node: Node<'_>) -> bool {
    node.send_node().is_some_and(|call| {
        call.kind() == Kind::Send
            && call.is_method("new")
            && !call.has_arguments()
            && call
                .receiver()
                .is_some_and(|on| on.is_global_const("Module"))
    })
}
