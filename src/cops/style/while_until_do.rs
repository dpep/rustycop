//! Adapted from RuboCop's `style/while_until_do.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::util::same_line;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/WhileUntilDo", |_config| Ok(WhileUntilDo))
}

struct WhileUntilDo;

impl Cop for WhileUntilDo {
    fn interests(&self) -> Interests {
        Interests::new()
            .kinds(&[Kind::While, Kind::Until])
            .multiline()
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let (Some(begin), Some(condition)) = (node.loc(Part::Begin), node.condition()) else {
            return;
        };
        if !node.is_multiline()
            || !node.has_do()
            || node.body().is_some_and(|body| same_line(cx, begin, body))
        {
            return;
        }
        let keyword = node.keyword().unwrap_or_default();
        let message = format!("Do not use `do` with multi-line `{keyword}`.");
        cx.offense_with_fix(begin, message, |fixer, _| {
            fixer.remove(Span::new(condition.span().end, begin.end));
        });
    }
}
