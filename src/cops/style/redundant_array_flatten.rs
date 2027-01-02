//! Adapted from RuboCop's `style/redundant_array_flatten.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/RedundantArrayFlatten", |_| Ok(RedundantArrayFlatten))
}

struct RedundantArrayFlatten;

impl Cop for RedundantArrayFlatten {
    fn interests(&self) -> Interests {
        Interests::new().calls(&["flatten"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let joins = |parent: Node<'_>| {
            let mut arguments = parent.arguments();
            parent.kind().is_call()
                && parent.is_method("join")
                && arguments.next().is_none_or(|it| it.kind() == Kind::Nil)
                && arguments.is_empty()
        };
        let dot = node.loc(Part::Dot).filter(|_| node.receiver().is_some());
        let Some(dot) = dot.filter(|_| node.arguments().count() < 2) else {
            return;
        };
        if node.parent().is_some_and(joins) {
            let redundant = dot.to(node.span());
            cx.offense_with_fix(redundant, "Remove the redundant `flatten`.", |fixer, _| {
                fixer.remove(redundant)
            });
        }
    }
}
