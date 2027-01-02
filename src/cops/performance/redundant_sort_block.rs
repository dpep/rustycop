//! Adapted from rubocop-performance's `performance/redundant_sort_block.rb` (MIT, Copyright (c) 2012-26 Bozhidar Batsov).

use crate::cops::support::range_help::from_selector;
use crate::cops::support::sort_block::{interests, sort_of};
use crate::plugin::{Cop, CopDef, Cx, Interests, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Performance/RedundantSortBlock", |_| Ok(RedundantSortBlock))
}

struct RedundantSortBlock;

impl Cop for RedundantSortBlock {
    fn interests(&self) -> Interests {
        interests()
    }

    fn on_node<'a>(&self, block: Node<'a>, cx: &mut Cx<'a>) {
        if let Some(at) = sort_of(block, false).and_then(|sort| from_selector(sort, block)) {
            cx.offense_with_fix(at, "Use `sort` without block.", |fixer, _| {
                fixer.replace(at, "sort");
            });
        }
    }
}
