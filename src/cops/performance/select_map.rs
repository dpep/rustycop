//! Adapted from rubocop-performance's `performance/select_map.rb` (MIT, Copyright (c) 2012-26 Bozhidar Batsov).

use crate::cops::support::range_help::from_selector;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Performance/SelectMap", |_| Ok(SelectMap)).min_ruby(2, 7)
}

struct SelectMap;

impl Cop for SelectMap {
    fn interests(&self) -> Interests {
        Interests::new().calls(&["select", "filter"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let block = |it: Node<'a>| it.parent().filter(|it| it.kind() == Kind::Block);
        let map = block(node).unwrap_or(node).parent();
        let is_map = |it: &Node<'_>| it.kind().is_call() && it.is_method("map");
        let Some(map) = map.filter(is_map) else {
            return;
        };
        if node
            .first_argument()
            .is_some_and(|it| it.kind() != Kind::BlockPass)
        {
            return;
        }
        if let Some(at) = from_selector(node, block(map).unwrap_or(map)) {
            let name = node.method_name().unwrap_or_default();
            cx.offense(at, format!("Use `filter_map` instead of `{name}.map`."));
        }
    }
}
