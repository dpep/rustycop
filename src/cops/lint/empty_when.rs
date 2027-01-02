//! Adapted from RuboCop's `lint/empty_when.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::comments_help::{comments_contain_disables, contains_comments};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/EmptyWhen", |config| {
        let allows_comments = config.is_on("AllowComments");
        Ok(EmptyWhen { allows_comments })
    })
}

struct EmptyWhen {
    allows_comments: bool,
}

impl Cop for EmptyWhen {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Case]).directives()
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        for when in node.when_branches().filter(|when| when.body().is_none()) {
            let is_explained = self.allows_comments
                && contains_comments(when, cx)
                && !comments_contain_disables(when, "Lint/EmptyWhen", cx);
            if !is_explained {
                cx.offense(when, "Avoid `when` branches without a body.");
            }
        }
    }
}
