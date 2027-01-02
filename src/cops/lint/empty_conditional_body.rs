//! Adapted from RuboCop's `lint/empty_conditional_body.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::comments_help::{comments_contain_disables, contains_comments};
use crate::cops::support::range_help::offset_by;
use crate::cops::support::util::same_line;
use crate::plugin::{Cop, CopDef, Cx, Fixer, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/EmptyConditionalBody", |config| {
        let allows_comments = config.is_on("AllowComments");
        Ok(EmptyConditionalBody { allows_comments })
    })
}

struct EmptyConditionalBody {
    allows_comments: bool,
}

impl Cop for EmptyConditionalBody {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::If]).directives()
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let (begin, end) = (node.loc(Part::Begin), node.loc(Part::End));
        let is_on_one_line = begin
            .zip(end)
            .is_some_and(|(begin, end)| same_line(cx, begin, end));
        if node.body().is_some() || is_on_one_line {
            return;
        }
        let is_explained = self.allows_comments
            && contains_comments(node, cx)
            && !comments_contain_disables(node, "Lint/EmptyConditionalBody", cx);
        if is_explained {
            return;
        }
        let other = node.loc(Part::Else);
        let end = other.map_or(node.span().end, |other| other.start);
        let keyword = node.keyword().unwrap_or_default();
        let message = format!("Avoid `{keyword}` branches without a body.");
        cx.offense_with_fix(Span::new(node.span().start, end), message, |fixer, cx| {
            let other = other.filter(|other| cx.text(*other) == "else" && !node.is_elsif());
            if let (Some(other), Some(branch)) = (other, node.else_branch()) {
                flip_else(fixer, node, other, branch, cx);
            }
        });
    }
}

/// `flip_orphaned_else`
fn flip_else(fixer: &mut Fixer, node: Node<'_>, other: Span, branch: Node<'_>, cx: &Cx<'_>) {
    let Some(condition) = node.condition() else {
        return;
    };
    let keyword = node.inverse_keyword();
    fixer.replace(other, format!("{keyword} {}", condition.source()));
    let start = node.span().start;
    let is_first = is_first_branch(node) && branch.kind() != Kind::If;
    if is_first || condition.last_line() == cx.line(other.start) {
        fixer.remove(Span::new(start, other.start));
        return;
    }
    // RuboCop extends the range by the length of the line, less where the condition ends.
    let end = condition.span().end;
    let line = cx.source().line_span(cx.line(end));
    let size = i64::from(cx.source().chars(line)) - i64::from(cx.column(end)) + 1;
    fixer.remove(Span::new(start, offset_by(cx, end, size)));
}

/// `empty_if_branch?`
fn is_first_branch(node: Node<'_>) -> bool {
    let Some(parent) = node.parent() else {
        return false;
    };
    let is_empty = |branch: Node<'_>| branch.kind() == Kind::If && branch.body().is_none();
    parent.kind() != Kind::If || parent.if_branch().is_none_or(is_empty)
}
