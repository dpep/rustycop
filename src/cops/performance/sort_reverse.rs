//! Adapted from rubocop-performance's `performance/sort_reverse.rb` (MIT, Copyright (c) 2012-26 Bozhidar Batsov).

use crate::cops::support::range_help::from_selector;
use crate::cops::support::sort_block::{interests, sort_of};
use crate::plugin::{Cop, CopDef, Cx, Interests, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Performance/SortReverse", |_| Ok(SortReverse))
}

struct SortReverse;

impl Cop for SortReverse {
    fn interests(&self) -> Interests {
        interests()
    }

    fn on_node<'a>(&self, block: Node<'a>, cx: &mut Cx<'a>) {
        let Some(sort) = sort_of(block, true) else {
            return;
        };
        let Some(dot) = sort.loc(Part::Dot) else {
            return cx.hand_over("RuboCop fails on a `sort` without a receiver");
        };
        if let Some(at) = from_selector(sort, block) {
            let prefer = format!("sort{}reverse", cx.text(dot));
            let message = format!("Use `{prefer}` instead.");
            cx.offense_with_fix(at, message, |fixer, _| fixer.replace(at, prefer));
        }
    }
}
