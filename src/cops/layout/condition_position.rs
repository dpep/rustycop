//! Adapted from RuboCop's `layout/condition_position.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::range_help::by_whole_lines_with_newline;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/ConditionPosition", |_| Ok(ConditionPosition))
}

struct ConditionPosition;

impl Cop for ConditionPosition {
    fn interests(&self) -> Interests {
        Interests::new()
            .kinds(&[Kind::If, Kind::While, Kind::Until])
            .multiline()
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let (Some(keyword), Some(condition)) = (node.loc(Part::Keyword), node.condition()) else {
            return;
        };
        if node.is_ternary()
            || node.is_modifier_form()
            || cx.line(keyword.start) == condition.first_line()
        {
            return;
        }
        let message = format!(
            "Place the condition on the same line as `{}`.",
            cx.text(keyword)
        );
        cx.offense_with_fix(condition, message, |fixer, cx| {
            fixer.insert_after(keyword, format!(" {}", condition.source()));
            let body = node.body();
            let body = body.filter(|body| body.first_line() == condition.last_line());
            fixer.remove(match body {
                Some(body) => Span::new(condition.span().start, body.span().start),
                None => by_whole_lines_with_newline(cx, condition),
            });
        });
    }
}
