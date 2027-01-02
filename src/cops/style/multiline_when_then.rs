//! Adapted from RuboCop's `style/multiline_when_then.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::range_help::{Side, Space, with_surrounding_space};
use crate::cops::support::util::same_line;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/MultilineWhenThen", |_config| Ok(MultilineWhenThen))
}

struct MultilineWhenThen;

impl Cop for MultilineWhenThen {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::When])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(then) = node.loc(Part::Begin).filter(|_| node.has_then()) else {
            return;
        };
        let (Some(first), Some(last)) = (node.conditions().next(), node.conditions().last()) else {
            return;
        };
        let ends_open = last.each_node().any(|it| {
            it.is_any(&[Kind::Irange, Kind::Erange])
                && it.range_end().is_none()
                && it.span().end == last.span().end
        });
        if first.first_line() != last.last_line()
            || ends_open
            || node.body().is_some_and(|body| same_line(cx, node, body))
        {
            return;
        }
        let message = "Do not use `then` for multiline `when` statement.";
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
