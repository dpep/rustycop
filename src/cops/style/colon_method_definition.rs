//! Adapted from RuboCop's `style/colon_method_definition.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/ColonMethodDefinition", |_config| {
        Ok(ColonMethodDefinition)
    })
}

struct ColonMethodDefinition;

impl Cop for ColonMethodDefinition {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Defs])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let operator = node.loc(Part::Operator);
        if let Some(operator) = operator.filter(|operator| cx.text(*operator) == "::") {
            let message = "Do not use `::` for defining class methods.";
            cx.offense_with_fix(operator, message, |fixer, _| fixer.replace(operator, "."));
        }
    }
}
