//! Adapted from RuboCop's `style/reverse_find.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::util::only;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/ReverseFind", |_| Ok(ReverseFind)).min_ruby(4, 0)
}

struct ReverseFind;

impl Cop for ReverseFind {
    fn interests(&self) -> Interests {
        Interests::new().calls(&["find", "detect"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(reverse) = node.receiver().filter(|it| it.kind().is_call()) else {
            return;
        };
        let is_reverse = reverse.is_method("reverse") || reverse.is_method("reverse_each");
        let takes_symbol = |it: Node<'_>| {
            it.kind() == Kind::BlockPass
                && it.first_child().is_some_and(|it| it.kind() == Kind::Sym)
        };
        if !is_reverse
            || reverse.has_arguments()
            || node.has_arguments() && !only(node.arguments()).is_some_and(takes_symbol)
        {
            return;
        }
        if let (Some(from), Some(to)) = (reverse.selector(), node.selector()) {
            let at = from.to(to);
            cx.offense_with_fix(at, "Use `rfind` instead.", |fixer, _| {
                fixer.replace(at, "rfind");
            });
        }
    }
}
