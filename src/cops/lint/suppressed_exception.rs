//! Adapted from RuboCop's `lint/suppressed_exception.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::source_lines::looks_like_comment;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/SuppressedException", |config| {
        let allows_comments = config.is_on("AllowComments");
        let allows_nil = config.is_on("AllowNil");
        Ok(SuppressedException {
            allows_comments,
            allows_nil,
        })
    })
}

struct SuppressedException {
    allows_comments: bool,
    allows_nil: bool,
}

impl Cop for SuppressedException {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Resbody])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let is_excused = match node.body() {
            Some(body) if body.kind() != Kind::Nil => true,
            body => {
                self.allows_nil && body.is_some()
                    || self.allows_comments && has_comment_before_end(node, cx)
            }
        };
        if !is_excused {
            cx.offense(node, "Do not suppress exceptions.");
        }
    }
}

/// `comment_between_rescue_and_end?`
fn has_comment_before_end(node: Node<'_>, cx: &Cx<'_>) -> bool {
    let has_end = |it: &Node<'_>| {
        it.kind() == Kind::Kwbegin || it.kind().is_any_def() || it.kind().is_any_block()
    };
    let Some(around) = node.ancestors().find(has_end) else {
        return false;
    };
    let end = around.loc(Part::End);
    let last = end.map_or(around.last_line(), |end| cx.line(end.start));
    (node.first_line() + 1..=last).any(|line| looks_like_comment(cx.line_text(line)))
}
