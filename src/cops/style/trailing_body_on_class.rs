//! Adapted from RuboCop's `style/trailing_body_on_class.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::alignment::Alignment;
use crate::cops::support::line_break::{correct_trailing_body, trailing_body};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/TrailingBodyOnClass", |config| {
        let alignment = Alignment::new(config);
        Ok(TrailingBodyOnClass { alignment })
    })
}

struct TrailingBodyOnClass {
    alignment: Alignment,
}

impl Cop for TrailingBodyOnClass {
    fn interests(&self) -> Interests {
        Interests::new()
            .kinds(&[Kind::Class, Kind::Sclass])
            .multiline()
            .tokens()
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(first) = trailing_body(node, cx) else {
            return;
        };
        let message = "Place the first line of class body on its own line.";
        cx.offense_with_fix(first, message, |fixer, cx| {
            correct_trailing_body(fixer, node, first, self.alignment, cx);
        });
    }
}
