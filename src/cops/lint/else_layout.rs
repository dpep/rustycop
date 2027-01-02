//! Adapted from RuboCop's `lint/else_layout.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::alignment::Alignment;
use crate::cops::support::util::same_line;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/ElseLayout", |config| {
        let alignment = Alignment::new(config);
        Ok(ElseLayout { alignment })
    })
}

struct ElseLayout {
    alignment: Alignment,
}

impl Cop for ElseLayout {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::If]).multiline()
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let is_list = |it: Node<'_>| it.kind() == Kind::Begin;
        if node.is_single_line()
            || node.has_then() && !node.else_branch().is_some_and(is_list)
            || !node.loc_is(Part::Else, "else")
        {
            return;
        }
        let (Some(keyword), Some(branch)) = (node.loc(Part::Else), node.else_branch()) else {
            return;
        };
        let first = if is_list(branch) {
            branch.first_child()
        } else {
            Some(branch)
        };
        let Some(first) = first.filter(|first| same_line(cx, *first, keyword)) else {
            return;
        };
        let message = "Odd `else` layout detected. Did you mean to use `elsif`?";
        cx.offense_with_fix(first, message, |fixer, cx| {
            fixer.insert_after(keyword, "\n");
            let space = Span::new(keyword.end, first.span().start);
            fixer.replace(space, self.alignment.indentation(node, cx));
        });
    }
}
