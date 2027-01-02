//! Adapted from RuboCop's `style/multiline_in_pattern_then.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::range_help::{Side, Space, with_surrounding_space};
use crate::cops::support::util::same_line;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/MultilineInPatternThen", |_| {
        Ok(MultilineInPatternThen)
    })
    .min_ruby(2, 7)
}

struct MultilineInPatternThen;

impl Cop for MultilineInPatternThen {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::InPattern])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let then = node.loc(Part::Begin).filter(|_| node.has_then());
        let Some((then, pattern)) = then.zip(node.pattern()) else {
            return;
        };
        let ends_open = pattern.each_node().any(|it| {
            it.is_any(&[Kind::Irange, Kind::Erange])
                && it.range_end().is_none()
                && it.span().end == pattern.span().end
        });
        if !pattern.is_single_line()
            || ends_open
            || node.body().is_some_and(|body| same_line(cx, node, body))
        {
            return;
        }
        let message = "Do not use `then` for multiline `in` statement.";
        cx.offense_with_fix(then, message, |fixer, cx| {
            let space = Space {
                side: Side::Left,
                newlines: false,
                ..Space::default()
            };
            fixer.remove(with_surrounding_space(cx, then, space));
        });
    }
}
