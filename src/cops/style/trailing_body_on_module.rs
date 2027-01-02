//! Adapted from RuboCop's `style/trailing_body_on_module.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::alignment::Alignment;
use crate::cops::support::line_break::{correct_trailing_body, trailing_body};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/TrailingBodyOnModule", |config| {
        let alignment = Alignment::new(config);
        Ok(TrailingBodyOnModule { alignment })
    })
}

struct TrailingBodyOnModule {
    alignment: Alignment,
}

impl Cop for TrailingBodyOnModule {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Module]).multiline().tokens()
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(first) = trailing_body(node, cx) else {
            return;
        };
        let message = "Place the first line of module body on its own line.";
        cx.offense_with_fix(first, message, |fixer, cx| {
            correct_trailing_body(fixer, node, first, self.alignment, cx);
        });
    }
}
