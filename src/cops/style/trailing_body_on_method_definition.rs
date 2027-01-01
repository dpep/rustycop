//! Adapted from RuboCop's `style/trailing_body_on_method_definition.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::alignment::Alignment;
use crate::cops::support::trailing_body::{correct_trailing_body, trailing_body};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/TrailingBodyOnMethodDefinition", |config| {
        let alignment = Alignment::new(config);
        Ok(TrailingBodyOnMethodDefinition { alignment })
    })
}

struct TrailingBodyOnMethodDefinition {
    alignment: Alignment,
}

impl Cop for TrailingBodyOnMethodDefinition {
    fn interests(&self) -> Interests {
        Interests::new().kinds(Kind::ANY_DEF).multiline().tokens()
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(first) = trailing_body(node, cx).filter(|_| !node.is_endless()) else {
            return;
        };
        let message =
            "Place the first line of a multi-line method definition's body on its own line.";
        cx.offense_with_fix(first, message, |fixer, cx| {
            correct_trailing_body(fixer, node, first, self.alignment, cx);
        });
    }
}
