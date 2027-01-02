//! Adapted from rubocop-rails' `rails/index_by.rb` (MIT, Copyright (c) 2012-26 Bozhidar Batsov).

use crate::cops::support::index_method::{check, interests};
use crate::plugin::{Cop, CopDef, Cx, Interests, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Rails/IndexBy", |config| {
        Ok(IndexBy {
            has_to_h_block: config.target_ruby() >= (2, 6),
        })
    })
}

struct IndexBy {
    has_to_h_block: bool,
}

impl Cop for IndexBy {
    fn interests(&self) -> Interests {
        interests()
    }

    fn on_node<'a>(&self, block: Node<'a>, cx: &mut Cx<'a>) {
        check(block, self.has_to_h_block, cx);
    }
}
