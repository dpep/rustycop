//! Adapted from RuboCop's `lint/top_level_return_with_argument.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/TopLevelReturnWithArgument", |_config| {
        Ok(TopLevelReturnWithArgument)
    })
}

struct TopLevelReturnWithArgument;

impl Cop for TopLevelReturnWithArgument {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Return])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let is_inside = |it: Node<'_>| it.kind().is_any_block() || it.kind().is_any_def();
        if !node.has_arguments() || node.ancestors().any(is_inside) {
            return;
        }
        let message = "Top level return with argument detected.";
        cx.offense_with_fix(node, message, |fixer, _| fixer.replace(node, "return"));
    }
}
