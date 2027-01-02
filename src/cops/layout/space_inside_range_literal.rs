//! Adapted from RuboCop's `layout/space_inside_range_literal.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::util::is_space;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/SpaceInsideRangeLiteral", |_config| {
        Ok(SpaceInsideRangeLiteral)
    })
}

struct SpaceInsideRangeLiteral;

impl Cop for SpaceInsideRangeLiteral {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Irange, Kind::Erange])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(operator) = node.loc(Part::Operator) else {
            return;
        };
        let before = node
            .range_begin()
            .map(|begin| Span::new(begin.span().end, operator.start));
        let after = node
            .range_end()
            .map(|end| Span::new(operator.end, end.span().start));
        let is_space = |at: &Span| !at.is_empty() && cx.text(*at).chars().all(is_space);
        let (before, after) = (before.filter(is_space), after.filter(is_space));
        let breaks_line = |at: Span| cx.text(at).starts_with('\n');
        if before.is_none() && after.is_none_or(breaks_line) {
            return;
        }
        cx.offense_with_fix(node, "Space inside range literal.", |fixer, _| {
            for space in [before, after].into_iter().flatten() {
                fixer.remove(space);
            }
        });
    }
}
