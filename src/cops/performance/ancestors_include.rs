//! Adapted from rubocop-performance's `performance/ancestors_include.rb` (MIT, Copyright (c) 2012-26 Bozhidar Batsov).

use crate::cops::support::util::only;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Performance/AncestorsInclude", |_| Ok(AncestorsInclude))
}

struct AncestorsInclude;

impl Cop for AncestorsInclude {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["include?"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let is_ancestors = |it: &Node<'_>| {
            it.kind() == Kind::Send && it.is_method("ancestors") && !it.has_arguments()
        };
        let (Some(ancestors), Some(superclass)) =
            (node.receiver().filter(is_ancestors), only(node.arguments()))
        else {
            return;
        };
        let subclass = ancestors.receiver();
        if subclass.is_some_and(|it| it.kind() != Kind::Const) {
            return;
        }
        let (Some(start), Some(end)) = (ancestors.selector(), node.selector()) else {
            return;
        };
        let at = Span::new(start.start, end.end);
        cx.offense_with_fix(
            at,
            "Use `<=` instead of `ancestors.include?`.",
            |fixer, _| {
                let subclass = subclass.map_or("self", Node::source);
                fixer.replace(node, format!("{subclass} <= {}", superclass.source()));
            },
        );
    }
}
