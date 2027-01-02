//! Adapted from RuboCop's `style/multiline_if_then.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::range_help::{Side, Space, with_surrounding_space};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/MultilineIfThen", |_config| Ok(MultilineIfThen))
}

struct MultilineIfThen;

impl Cop for MultilineIfThen {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::If]).multiline()
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(then) = node
            .loc(Part::Begin)
            .filter(|then| node.span().contains(*then))
        else {
            return;
        };
        let is_beside = |body: Node<'_>| body.first_line() == cx.line(then.start);
        if !node.is_multiline() || !node.has_then() || node.if_branch().is_some_and(is_beside) {
            return;
        }
        let keyword = node.keyword().unwrap_or_default();
        let message = format!("Do not use `then` for multi-line `{keyword}`.");
        cx.offense_with_fix(then, message, |fixer, cx| {
            let space = Space {
                side: Side::Left,
                ..Space::default()
            };
            fixer.remove(with_surrounding_space(cx, then, space));
        });
    }
}
