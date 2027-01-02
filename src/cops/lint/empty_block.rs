//! Adapted from RuboCop's `lint/empty_block.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Comment, Cop, CopDef, Cx, Interests, Kind, Mode, Node};

const NAME: &str = "Lint/EmptyBlock";

pub(crate) fn def() -> CopDef {
    CopDef::new(NAME, |config| {
        Ok(EmptyBlock {
            allows_comments: config.is_on("AllowComments"),
            allows_empty_lambdas: config.is_on("AllowEmptyLambdas"),
        })
    })
}

struct EmptyBlock {
    allows_comments: bool,
    allows_empty_lambdas: bool,
}

impl Cop for EmptyBlock {
    fn interests(&self) -> Interests {
        let interests = Interests::new().kinds(&[Kind::Block]);
        if self.allows_comments {
            interests.directives()
        } else {
            interests
        }
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if node.body().is_some()
            || self.allows_empty_lambdas && (node.is_lambda() || node.is_proc())
            || self.allows_comments && is_explained(node, cx)
        {
            return;
        }
        cx.offense(node, "Empty block detected.");
    }
}

/// `allow_comment?`
fn is_explained(node: Node<'_>, cx: &Cx<'_>) -> bool {
    let first = node.first_line();
    let mut lines = first..=node.last_line();
    lines.any(|line| cx.comment_on_line(line).is_some())
        && !cx
            .comment_on_line(first)
            .is_some_and(|comment| disables_this(comment, cx))
}

fn disables_this(comment: &Comment, cx: &Cx<'_>) -> bool {
    let directives = cx.directives();
    let mut directives_here = directives
        .iter()
        .filter(|it| it.comment.span == comment.span);
    directives_here.any(|it| {
        matches!(it.mode, Mode::Disable | Mode::DisableNext)
            && directives.cops_of(it).iter().any(|cop| cop == NAME)
    })
}
