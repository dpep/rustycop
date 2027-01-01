//! Code on the line where a definition starts: RuboCop's `TrailingBody` and
//! `LineBreakCorrector`.

use super::alignment::Alignment;
use super::util::same_line;
use crate::plugin::{Cx, Fixer, Kind, Node, Part, TokenKind};

/// The first statement of a body that starts on the definition's first line:
/// `trailing_body?` and `first_part_of`.
pub fn trailing_body<'a>(node: Node<'a>, cx: &mut Cx<'a>) -> Option<Node<'a>> {
    let body = node.body()?;
    if !node.is_multiline() || !same_line(cx, node, body) {
        return None;
    }
    if body.kind() != Kind::Begin {
        return Some(body);
    }
    let first = body.first_child();
    if first.is_none() {
        cx.hand_over("RuboCop fails on a body of `()`");
    }
    first
}

/// `correct_trailing_body`. Needs the cop's `interests` to say `tokens()`.
pub fn correct_trailing_body<'a>(
    fixer: &mut Fixer,
    node: Node<'a>,
    first: Node<'a>,
    alignment: Alignment,
    cx: &Cx<'a>,
) {
    let (Some(keyword), Some(body)) = (node.loc(Part::Keyword), node.body()) else {
        return;
    };
    let column = cx.column(keyword.start) as usize;
    let indent = " ".repeat(column + alignment.width.max(0) as usize);
    fixer.insert_before(first, format!("\n{indent}"));

    if let Some(comment) = cx.comment_on_line(node.first_line()) {
        let indent = " ".repeat(column);
        fixer.insert_before(node, format!("{}\n{indent}", cx.text(*comment)));
        fixer.remove(comment.span);
    }

    let before_body = node.span().start..body.span().start;
    let mut semicolons = cx
        .tokens()
        .iter()
        .filter(|token| token.kind == TokenKind::Semicolon);
    if let Some(semicolon) = semicolons.find(|token| before_body.contains(&token.span.start)) {
        fixer.remove(semicolon.span);
    }
}
