//! Adapted from RuboCop's `style/super_with_args_parentheses.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/SuperWithArgsParentheses", |_| {
        Ok(SuperWithArgsParentheses)
    })
}

struct SuperWithArgsParentheses;

impl Cop for SuperWithArgsParentheses {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Super])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let ends = node.first_argument().zip(node.last_argument());
        let Some((first, last)) = ends.filter(|_| !node.is_parenthesized()) else {
            return;
        };
        let message = "Use parentheses for `super` with arguments.";
        cx.offense_with_fix(node, message, |fixer, _| {
            if let Some(keyword) = node.selector() {
                fixer.replace(Span::new(keyword.end, first.span().start), "(");
                fixer.insert_after(last, ")");
            }
        });
    }
}
