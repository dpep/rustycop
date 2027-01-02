//! Adapted from RuboCop's `lint/require_range_parentheses.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::util::same_line;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/RequireRangeParentheses", |_| {
        Ok(RequireRangeParentheses)
    })
}

struct RequireRangeParentheses;

impl Cop for RequireRangeParentheses {
    fn interests(&self) -> Interests {
        Interests::new().kinds(Kind::RANGE).multiline()
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let (Some(begin), Some(end)) = (node.range_begin(), node.range_end()) else {
            return;
        };
        let Some(operator) = node.loc(Part::Operator) else {
            return;
        };
        let is_wrapped = node.parent().is_some_and(|it| it.kind() == Kind::Begin);
        if is_wrapped || same_line(cx, operator, end) {
            return;
        }
        let message = format!(
            "Wrap the range literal `{}{}` in parentheses to avoid confusion with an endless range.",
            begin.source(),
            cx.text(operator)
        );
        cx.offense(node, message);
    }
}
