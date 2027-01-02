//! Adapted from rubocop-performance's `performance/range_include.rb` (MIT, Copyright (c) 2012-26 Bozhidar Batsov).

use crate::cops::support::util::only;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Performance/RangeInclude", |_| Ok(RangeInclude))
}

struct RangeInclude;

impl Cop for RangeInclude {
    fn interests(&self) -> Interests {
        Interests::new().calls(&["include?", "member?"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let is_range = |it: Node<'_>| it.is_any(&[Kind::Irange, Kind::Erange]);
        let Some(receiver) = node.receiver() else {
            return;
        };
        let inside = only(receiver.children()).filter(|_| receiver.kind() == Kind::Begin);
        if !is_range(receiver) && !inside.is_some_and(is_range) {
            return;
        }
        if let (Some(selector), Some(name)) = (node.selector(), node.method_name()) {
            let message = format!("Use `Range#cover?` instead of `Range#{name}`.");
            cx.offense_with_fix(selector, message, |fixer, _| {
                fixer.replace(selector, "cover?")
            });
        }
    }
}
