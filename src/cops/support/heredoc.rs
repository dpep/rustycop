//! RuboCop's `Heredoc`.

use super::util::is_space;
use crate::plugin::{Cx, Node, Part, Span};

/// The heredocs of a file, as `on_heredoc` gets them.
pub fn all<'a>(cx: &Cx<'a>) -> impl Iterator<Item = Node<'a>> + use<'a> {
    let root = cx.root().into_iter();
    root.flat_map(|root| {
        let itself = Some(root).filter(|root| root.is_heredoc());
        itself.into_iter().chain(root.heredocs())
    })
}

/// The last lines of the heredocs that start in a node, itself included. They may be below it.
pub fn ends_of(node: Node<'_>) -> impl Iterator<Item = Span> {
    node.each_node()
        .filter_map(|inside| inside.loc(Part::HeredocEnd))
}

/// Whether the last line of a heredoc is in this range: the only end of a string that can be
/// between two parts of a call.
pub fn ends_in(cx: &Cx<'_>, at: Span) -> bool {
    all(cx).any(|heredoc| {
        heredoc
            .loc(Part::HeredocEnd)
            .is_some_and(|end| at.contains(end))
    })
}

/// `comment_or_heredoc_in?`: whether a comment or the end of a heredoc is between two lines
/// of this range.
pub fn is_or_comment_in(cx: &Cx<'_>, at: Span) -> bool {
    cx.text(at).contains('\n') && (!cx.comments_in(at).is_empty() || ends_in(cx, at))
}

/// Whether a comment or the end of a heredoc is lost when only a part of a node is kept.
pub fn is_or_comment_lost(cx: &Cx<'_>, node: Node<'_>, kept: Span) -> bool {
    if node.is_single_line() {
        return false;
    }
    let is_lost = |at: Span| node.span().contains(at) && !kept.contains(at);
    let mut comments = cx.comments_in(node).iter();
    comments.any(|comment| is_lost(comment.span))
        || all(cx).any(|it| it.loc(Part::HeredocEnd).is_some_and(is_lost))
}

/// The least indentation of the lines that aren't blank.
pub fn indent_level(code: &str) -> usize {
    let lines = code.split_inclusive('\n');
    let indentations = lines.filter_map(|line| {
        line.find(|c| !is_space(c)).or_else(|| {
            // The last line has no newline that makes it blank.
            (!line.ends_with('\n')).then_some(line.len())
        })
    });
    indentations.min().unwrap_or(0)
}
