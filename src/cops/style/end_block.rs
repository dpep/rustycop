//! Adapted from RuboCop's `style/end_block.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/EndBlock", |_config| Ok(EndBlock))
}

struct EndBlock;

impl Cop for EndBlock {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Postexe])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if let Some(keyword) = node.loc(Part::Keyword) {
            let message = "Avoid the use of `END` blocks. Use `Kernel#at_exit` instead.";
            cx.offense_with_fix(keyword, message, |fixer, _| {
                fixer.replace(keyword, "at_exit")
            });
        }
    }
}
