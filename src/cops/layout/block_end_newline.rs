//! Adapted from RuboCop's `layout/block_end_newline.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::util::{begins_its_line, is_space, same_line};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/BlockEndNewline", |_config| Ok(BlockEndNewline))
}

struct BlockEndNewline;

impl Cop for BlockEndNewline {
    fn interests(&self) -> Interests {
        Interests::new().kinds(Kind::ANY_BLOCK).multiline()
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(end) = misplaced_end(node, cx) else {
            return;
        };
        let Some(last) = node.children().last().filter(|last| last.has_span()) else {
            return cx.hand_over("RuboCop fails on a block with nothing but a `;`");
        };
        let at = Span::new(last.span().end, end.end);
        let code = cx.text(at).trim_start_matches(is_space);
        if code.starts_with(';') {
            return;
        }
        let (line, column) = (cx.line(end.start), cx.column(end.start) + 1);
        let message = format!("Expression at {line}, {column} should be on its own line.");
        cx.offense_with_fix(end, message, |fixer, cx| {
            if moves_inner_end(node, end, cx) {
                return;
            }
            let Some(heredoc_end) = heredoc_end_after(node, end) else {
                return fixer.replace(at, format!("\n{code}"));
            };
            let moved = Span::new(at.start, code_end(end, cx));
            fixer.remove(moved);
            let code = cx.text(moved).trim_matches(is_space);
            fixer.insert_after(heredoc_end, format!("\n{code}"));
        });
    }
}

/// The `}` or `end` of a block on several lines, if there is code before it on its line.
fn misplaced_end(node: Node<'_>, cx: &Cx<'_>) -> Option<Span> {
    let end = node.loc(Part::End)?;
    (!node.is_single_line() && !begins_its_line(cx, end)).then_some(end)
}

/// `overlaps_inner_heredoc_correction?`
fn moves_inner_end(node: Node<'_>, end: Span, cx: &Cx<'_>) -> bool {
    let mut blocks = node.descendants().filter(|it| it.kind().is_any_block());
    blocks.any(|block| {
        misplaced_end(block, cx).is_some_and(|inner| {
            same_line(cx, inner, end) && heredoc_end_after(block, inner).is_some()
        })
    })
}

/// `heredoc_argument_after_block_end`, for the last call in the body.
fn heredoc_end_after(node: Node<'_>, end: Span) -> Option<Span> {
    let calls = std::iter::successors(node.body(), |call| call.receiver());
    let mut heredocs = calls
        .take_while(|call| call.kind().is_call())
        .filter_map(|call| {
            let is_heredoc = |it: &Node<'_>| it.kind() == Kind::Str && it.is_heredoc();
            call.arguments().filter(is_heredoc).last()
        });
    let heredoc_end = heredocs.next()?.loc(Part::HeredocEnd)?;
    (heredoc_end.start > end.start).then_some(heredoc_end)
}

/// Where the code of the line ends, without a comment.
fn code_end(end: Span, cx: &Cx<'_>) -> u32 {
    let line = cx.line(end.end);
    let Some(comment) = cx.comment_on_line(line) else {
        return cx.source().line_span(line).end;
    };
    let code = cx.text(Span::new(end.end, comment.span.start));
    end.end + code.trim_end_matches(is_space).len() as u32
}
