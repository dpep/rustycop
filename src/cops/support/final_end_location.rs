//! Where a block ends with its heredocs: rubocop-rspec's `FinalEndLocation`.

use crate::plugin::{Cx, Node, Part, Span};

/// Its `end`, or the end of a heredoc that goes on after that.
pub fn final_end_location(node: Node<'_>, cx: &Cx<'_>) -> Span {
    let end = node.span().end;
    let end = node.loc(Part::End).unwrap_or(Span::new(end, end));
    last_of(end, node, |at| cx.line(at.start))
}

/// `final_body_location`: the same for a body, which has no `end`.
pub fn final_body_location(body: Node<'_>, cx: &Cx<'_>) -> Span {
    last_of(body.span(), body, |at| cx.line(at.end))
}

/// The first one on the last line.
fn last_of(end: Span, node: Node<'_>, line: impl Fn(Span) -> u32) -> Span {
    let heredocs = std::iter::once(node).chain(node.heredocs());
    let heredocs = heredocs.filter_map(|it| it.loc(Part::HeredocEnd));
    heredocs.fold(
        end,
        |last, it| if line(it) > line(last) { it } else { last },
    )
}
