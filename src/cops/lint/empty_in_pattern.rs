//! Adapted from RuboCop's `lint/empty_in_pattern.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::comments_help::{comments_contain_disables, contains_comments};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/EmptyInPattern", |config| {
        let allows_comments = config.is_on("AllowComments");
        Ok(EmptyInPattern { allows_comments })
    })
    .min_ruby(2, 7)
}

struct EmptyInPattern {
    allows_comments: bool,
}

impl Cop for EmptyInPattern {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::CaseMatch]).directives()
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        for branch in node.in_pattern_branches().filter(|it| it.body().is_none()) {
            let is_explained = self.allows_comments
                && contains_comments(branch, cx)
                && !comments_contain_disables(branch, "Lint/EmptyInPattern", cx);
            if !is_explained {
                cx.offense(branch, "Avoid `in` branches without a body.");
            }
        }
    }
}
