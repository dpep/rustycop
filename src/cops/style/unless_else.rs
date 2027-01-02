//! Adapted from RuboCop's `style/unless_else.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::ignored_node::{ignore_node, is_part_of_ignored_node};
use crate::cops::support::util::swap;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/UnlessElse", |_config| Ok(UnlessElse))
}

struct UnlessElse;

impl Cop for UnlessElse {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::If])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if !node.is_unless() {
            return;
        }
        let places = (
            node.loc(Part::Keyword),
            node.loc(Part::Else),
            node.loc(Part::End),
        );
        let ((Some(keyword), Some(other), Some(end)), Some(condition)) = (places, node.condition())
        else {
            return;
        };
        let message =
            "Do not use `unless` with `else`. Rewrite these with the positive case first.";
        cx.offense_with_fix(node, message, |fixer, cx| {
            if is_part_of_ignored_node(cx, node) {
                return;
            }
            fixer.replace(keyword, "if");
            let begin = node.loc(Part::Begin).unwrap_or(condition.span());
            let body = Span::new(begin.end, other.start);
            swap(fixer, body, Span::new(other.end, end.start), cx);
        });
        ignore_node(cx, node);
    }
}
