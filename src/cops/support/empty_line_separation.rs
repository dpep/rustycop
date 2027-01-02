//! An empty line after a part of a spec: rubocop-rspec's `EmptyLineSeparation`.

use super::directive_comment::enables;
use super::source_lines::{code_line, is_blank};
use super::util::is_space;
use crate::plugin::{Cx, Kind, Node, Part, Span};

/// `message` gets the name of the method.
pub fn missing_separating_line_offense<'a>(
    node: Node<'a>,
    cx: &mut Cx<'a>,
    message: impl FnOnce(&str) -> String,
) {
    let parent = node.parent().filter(|parent| parent.kind() == Kind::Begin);
    if parent.is_none() || node.right_sibling().is_none() {
        return;
    }
    let Some(at) = missing_separating_line(node, cx) else {
        return;
    };
    let call = node.send_node().unwrap_or(node);
    let message = message(call.method_name().unwrap_or_default());
    cx.offense_with_fix(at, message, |fixer, _| fixer.insert_after(at, "\n"));
}

/// Whether it and the next one of its sort take up a line each.
pub fn is_in_row_of_one_liners<'a>(node: Node<'a>, is_one: impl Fn(Node<'a>) -> bool) -> bool {
    let next = node.right_sibling().filter(|next| is_one(*next));
    next.is_some_and(Node::is_single_line) && node.is_single_line()
}

/// The line that it should follow, without indentation.
fn missing_separating_line(node: Node<'_>, cx: &Cx<'_>) -> Option<Span> {
    let end = final_end_line(node, cx);
    let (mut line, mut enables_at) = (end, None);
    while let Some(comment) = cx.comment_on_line(line + 1) {
        line += 1;
        if enables(comment, cx) {
            enables_at = Some(line);
        }
    }
    if code_line(cx, line + 1).is_none_or(is_blank) {
        return None;
    }
    let last = enables_at.unwrap_or(end);
    let text = cx.line_text(last);
    let line_start = cx.source().line_starts()[last as usize - 1];
    let code = text.trim_start_matches(|c| is_space(c) || c == '\0');
    let line_end = line_start + text.len() as u32;
    Some(Span::new(line_end - code.len() as u32, line_end))
}

/// The line of `final_end_location`: heredocs can go on after the node.
fn final_end_line(node: Node<'_>, cx: &Cx<'_>) -> u32 {
    let end = node.loc(Part::End).unwrap_or(node.span()).end;
    let heredocs = node.heredocs().filter_map(|it| it.loc(Part::HeredocEnd));
    let ends = heredocs.map(|end| cx.line(end.start));
    ends.fold(cx.line(end), u32::max)
}
