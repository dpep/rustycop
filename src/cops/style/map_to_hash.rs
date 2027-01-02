//! Adapted from RuboCop's `style/map_to_hash.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::map_to::{mapped, remove_conversion};
use crate::cops::support::util::only;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/MapToHash", |_| Ok(MapToHash)).min_ruby(2, 6)
}

struct MapToHash;

impl Cop for MapToHash {
    fn interests(&self) -> Interests {
        Interests::new().calls(&["to_h"])
    }

    fn on_node<'a>(&self, to_h: Node<'a>, cx: &mut Cx<'a>) {
        let Some(map) = mapped(to_h) else {
            return;
        };
        let (Some(name), Some(dot)) = (map.selector(), to_h.loc(Part::Dot)) else {
            return;
        };
        let (method, dot) = (cx.text(name), cx.text(dot));
        let message = format!("Pass a block to `to_h` instead of calling `{method}{dot}to_h`.");
        cx.offense_with_fix(name, message, |fixer, cx| {
            remove_conversion(fixer, to_h, cx);
            if let Some(map_dot) = map.loc(Part::Dot) {
                fixer.replace(map_dot, dot);
            }
            fixer.replace(name, "to_h");
            if let Some(pair) = map.block_node().and_then(destructured) {
                let source = pair.source();
                fixer.replace(pair, &source[1..source.len() - 1]);
            }
        });
    }
}

/// `destructuring_argument`: the `(a, b)` of `|(a, b)|`, which `to_h` takes apart itself
fn destructured(block: Node<'_>) -> Option<Node<'_>> {
    let args = block.args().filter(|_| block.kind() == Kind::Block)?;
    let pair = only(args.children()).filter(|it| it.kind() == Kind::Mlhs)?;
    let mut parts = pair.children();
    parts.all(|it| it.kind() == Kind::Arg).then_some(pair)
}
