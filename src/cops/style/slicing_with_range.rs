//! Adapted from RuboCop's `style/slicing_with_range.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::range_help::arguments;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Literal, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/SlicingWithRange", |config| {
        let allows_beginless = config.target_ruby() >= (2, 7);
        Ok(SlicingWithRange { allows_beginless })
    })
    .min_ruby(2, 6)
}

struct SlicingWithRange {
    allows_beginless: bool,
}

impl Cop for SlicingWithRange {
    fn interests(&self) -> Interests {
        Interests::new().calls(&["[]"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(range) = node.first_argument() else {
            return;
        };
        if range.right_sibling().is_some() || !range.is_any(&[Kind::Irange, Kind::Erange]) {
            return;
        }
        let dot = node.loc(Part::Dot);
        let (Some(at), Some(operator)) = (
            dot.map(|dot| dot.to(node.span())).or(node.selector()),
            range.loc(Part::Operator).map(|operator| cx.text(operator)),
        ) else {
            return;
        };
        let (begin, end) = (range.range_begin(), range.range_end());
        let is_nil = |it: Node<'_>| it.kind() == Kind::Nil;
        let reaches_end =
            end.is_some_and(|it| is_nil(it) || range.kind() == Kind::Irange && is_integer(it, -1));
        let (removed, preferred) = match (begin, end) {
            (Some(begin), _) if reaches_end && is_integer(begin, 0) => {
                let message = format!("Remove the useless `{}`.", cx.text(at));
                return cx.offense_with_fix(at, message, |fixer, _| fixer.remove(at));
            }
            (Some(begin), Some(end)) if reaches_end => {
                (end, format!("{}{operator}", begin.source()))
            }
            (Some(begin), Some(end))
                if is_nil(begin) && range.kind() == Kind::Irange && self.allows_beginless =>
            {
                (begin, format!("{operator}{}", end.source()))
            }
            _ => return,
        };
        let message = match dot {
            Some(_) if !node.is_parenthesized() => return,
            Some(_) => {
                let current = arguments(node).map_or("", |at| cx.text(at));
                format!("Prefer `{preferred}` over `{current}`.")
            }
            None => format!("Prefer `[{preferred}]` over `{}`.", cx.text(at)),
        };
        cx.offense_with_fix(at, message, |fixer, _| fixer.remove(removed));
    }
}

fn is_integer(node: Node<'_>, value: i64) -> bool {
    node.kind() == Kind::Int && matches!(node.value(), Some(Literal::Int(it)) if it == value)
}
