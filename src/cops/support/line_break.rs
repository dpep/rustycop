//! Putting code on a line of its own: RuboCop's `LineBreakCorrector` and `TrailingBody`.

use super::alignment::Alignment;
use super::util::same_line;
use crate::plugin::{Cx, Fixer, Kind, Node, Part, Span, TokenKind};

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
    let Some(body) = node.body() else {
        return;
    };
    break_line_before(fixer, first, node, alignment.width, cx);
    move_comment(fixer, node, cx);

    let before_body = node.span().start..body.span().start;
    let mut semicolons = cx
        .tokens()
        .iter()
        .filter(|token| token.kind == TokenKind::Semicolon);
    if let Some(semicolon) = semicolons.find(|token| before_body.contains(&token.span.start)) {
        fixer.remove(semicolon.span);
    }
}

/// Indents what is on the new line this much more than the definition's keyword.
pub fn break_line_before(
    fixer: &mut Fixer,
    at: impl Into<Span>,
    definition: Node<'_>,
    width: i64,
    cx: &Cx<'_>,
) {
    let indent = " ".repeat(keyword_column(definition, cx) + width.max(0) as usize);
    fixer.insert_before(at, format!("\n{indent}"));
}

/// Puts the comment on the definition's first line above it.
pub fn move_comment(fixer: &mut Fixer, definition: Node<'_>, cx: &Cx<'_>) {
    if let Some(comment) = cx.comment_on_line(definition.first_line()) {
        let indent = " ".repeat(keyword_column(definition, cx));
        fixer.insert_before(definition, format!("{}\n{indent}", cx.text(*comment)));
        fixer.remove(comment.span);
    }
}

fn keyword_column(definition: Node<'_>, cx: &Cx<'_>) -> usize {
    let keyword = definition.loc(Part::Keyword);
    keyword.map_or(0, |keyword| cx.column(keyword.start) as usize)
}
