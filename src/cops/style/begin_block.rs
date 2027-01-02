//! Adapted from RuboCop's `style/begin_block.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/BeginBlock", |_config| Ok(BeginBlock))
}

struct BeginBlock;

impl Cop for BeginBlock {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Preexe])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if let Some(keyword) = node.loc(Part::Keyword) {
            cx.offense(keyword, "Avoid the use of `BEGIN` blocks.");
        }
    }
}
