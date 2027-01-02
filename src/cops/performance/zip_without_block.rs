//! Adapted from rubocop-performance's `performance/zip_without_block.rb` (MIT, Copyright (c) 2012-26 Bozhidar Batsov).

use crate::cops::support::range_help::from_selector;
use crate::cops::support::util::{only, only_parameter};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Performance/ZipWithoutBlock", |_| Ok(ZipWithoutBlock))
}

struct ZipWithoutBlock;

impl Cop for ZipWithoutBlock {
    fn interests(&self) -> Interests {
        Interests::new().blocks_of(&["map", "collect"])
    }

    fn on_node<'a>(&self, block: Node<'a>, cx: &mut Cx<'a>) {
        let body = block.body().filter(|it| it.kind() == Kind::Array);
        let item = body.and_then(|it| only(it.children()));
        if !item.is_some_and(|it| it.kind() == Kind::Lvar) || only_parameter(block).is_none() {
            return;
        }
        let is_map =
            |it: &Node<'_>| it.kind().is_call() && it.receiver().is_some() && !it.has_arguments();
        let map = block.send_node().filter(is_map);
        if let Some(at) = map.and_then(|map| from_selector(map, block)) {
            let message = "Use `zip` without a block argument instead.";
            cx.offense_with_fix(at, message, |fixer, _| fixer.replace(at, "zip"));
        }
    }
}
