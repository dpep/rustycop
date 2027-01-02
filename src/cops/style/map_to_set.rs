//! Adapted from RuboCop's `style/map_to_set.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::map_to::{mapped, remove_conversion};
use crate::plugin::{Cop, CopDef, Cx, Interests, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/MapToSet", |_| Ok(MapToSet))
}

struct MapToSet;

impl Cop for MapToSet {
    fn interests(&self) -> Interests {
        Interests::new().calls(&["to_set"])
    }

    fn on_node<'a>(&self, to_set: Node<'a>, cx: &mut Cx<'a>) {
        let map = mapped(to_set);
        let Some((map, name)) = map.and_then(|map| Some((map, map.selector()?))) else {
            return;
        };
        let method = map.method_name().unwrap_or_default();
        let message = format!("Pass a block to `to_set` instead of calling `{method}.to_set`.");
        cx.offense_with_fix(name, message, |fixer, cx| {
            remove_conversion(fixer, to_set, cx);
            fixer.replace(name, "to_set");
        });
    }
}
