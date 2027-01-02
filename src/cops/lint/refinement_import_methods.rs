//! Adapted from RuboCop's `lint/refinement_import_methods.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/RefinementImportMethods", |config| {
        Ok(RefinementImportMethods {
            is_removed: config.target_ruby() >= (3, 2),
        })
    })
    .min_ruby(3, 1)
}

struct RefinementImportMethods {
    is_removed: bool,
}

impl Cop for RefinementImportMethods {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["include", "prepend"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let is_refinement = |it: Node<'_>| it.kind() == Kind::Block && it.is_method("refine");
        if node.receiver().is_some() || !node.parent().is_some_and(is_refinement) {
            return;
        }
        if let (Some(name), Some(at)) = (node.method_name(), node.selector()) {
            let reason = match self.is_removed {
                true => "it was removed in Ruby 3.2",
                false => "it is deprecated in Ruby 3.1",
            };
            let message = format!("Use `import_methods` instead of `{name}` because {reason}.");
            cx.offense_with_fix(at, message, |fixer, _| fixer.replace(at, "import_methods"));
        }
    }
}
