use crate::cops::support::alignment::Alignment;
use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::source_lines::lines_of;
use crate::cops::support::util::{begins_its_line, is_space, same_line};
use crate::plugin::{Cop, CopDef, Cx, Fixer, Interests, Kind, Node, Part, Span, TokenKind};

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/BlockAlignment", |config| {
        let styles = [
            ("either", Style::Either),
            ("start_of_block", Style::StartOfBlock),
            ("start_of_line", Style::StartOfLine),
        ];
        let style = EnforcedStyle::of(config, "EnforcedStyleAlignWith", &styles)?;
        Ok(BlockAlignment {
            style: style.chosen(),
            uses_tabs: Alignment::new(config).uses_tabs,
        })
    })
}

#[derive(Clone, Copy, PartialEq)]
enum Style {
    Either,
    StartOfBlock,
    StartOfLine,
}

struct BlockAlignment {
    style: Style,
    uses_tabs: bool,
}

impl Cop for BlockAlignment {
    fn interests(&self) -> Interests {
        Interests::new().multiline().kinds(Kind::ANY_BLOCK).tokens()
    }

    fn on_node<'a>(&self, block: Node<'a>, cx: &mut Cx<'a>) {
        let (Some(begin), Some(end)) = (block.loc(Part::Begin), block.loc(Part::End)) else {
            return;
        };
        if !begins_its_line(cx, end) {
            return;
        }
        let start = match self.style {
            Style::StartOfLine => start_of_line(block, cx),
            _ => start_of_expression(block),
        };
        let column = cx.column(end.start);
        if self.style != Style::StartOfBlock && cx.column(start.span().start) == column {
            return;
        }
        // Lining up with the line that has the `do` is a style for chains of blocks.
        let anchor = code_of_line(do_anchor(block, begin, cx), cx);
        let fits = cx.column(anchor.start) == column
            || self.style == Style::Either && cx.column(code_of_line(begin, cx).start) == column;
        if fits && self.style != Style::StartOfLine {
            return;
        }
        let other = match self.style {
            Style::Either if anchor.start != start.span().start => {
                format!(" or {}", describe(anchor, cx))
            }
            _ => String::new(),
        };
        let preferred = match self.style {
            Style::StartOfBlock => anchor,
            _ => start.span(),
        };
        let message = format!(
            "{} is not aligned with {}{other}.",
            describe(end, cx),
            describe(preferred, cx),
        );
        cx.offense_with_fix(end, message, |fixer, cx| {
            let start = match self.style {
                Style::StartOfBlock => anchor,
                _ => start_of_line(block, cx).span(),
            };
            self.move_end(fixer, end, start, cx);
        });
    }
}

impl BlockAlignment {
    fn move_end(&self, fixer: &mut Fixer, end: Span, start: Span, cx: &Cx<'_>) {
        let line = cx.source().line_span(cx.line(end.start));
        let space = Span::new(line.start, end.start);
        if self.uses_tabs && begins_its_line(cx, start) {
            let other = cx.source().line_span(cx.line(start.start));
            let indentation = cx.text(Span::new(other.start, start.start));
            if indentation != cx.text(space) {
                fixer.replace(space, indentation);
            }
            return;
        }
        let by = i64::from(cx.column(start.start)) - i64::from(cx.column(end.start));
        if by > 0 {
            fixer.insert_before(end, " ".repeat(by as usize));
        } else if by < 0 {
            fixer.remove(Span::new(end.start - by.unsigned_abs() as u32, end.start));
        }
    }
}

/// `start_for_block_node`: the outermost expression on the block's line that it is the
/// value of, or the end.
fn start_of_expression(block: Node<'_>) -> Node<'_> {
    let mut start = block;
    while let Some(parent) = start.parent()
        && is_target(parent, start)
        && (parent.kind() == Kind::Masgn || parent.first_line() == start.first_line())
    {
        start = parent;
    }
    left_side(start)
}

/// `block_end_align_target?`
fn is_target(parent: Node<'_>, child: Node<'_>) -> bool {
    let kind = parent.kind();
    let is_receiver = |call: Node<'_>| call.receiver().is_some_and(|r| r.is(child));
    kind.is_any_def()
        || matches!(kind, Kind::Splat | Kind::And | Kind::Or)
        || parent.is_assignment()
        || kind == Kind::Send
            && (parent.is_method("<<") || is_receiver(parent) && !parent.is_method("[]"))
}

/// `start_for_line_node`: the outermost node that starts on the same line.
fn start_of_line<'a>(block: Node<'a>, cx: &Cx<'a>) -> Node<'a> {
    let start = start_of_expression(block);
    let ancestors = start.ancestors();
    let on_line = ancestors.take_while(|ancestor| same_line(cx, *ancestor, start));
    left_side(on_line.last().unwrap_or(start))
}

/// An assignment is named by what it assigns to.
fn left_side(mut node: Node<'_>) -> Node<'_> {
    while matches!(node.kind(), Kind::OpAsgn | Kind::Masgn)
        && let Some(target) = node.lhs()
    {
        node = target;
    }
    node
}

/// `do_line_anchor_loc`: the `do`, or the method's name if the line with the `do` starts
/// inside an argument. Its indentation means nothing then.
fn do_anchor(block: Node<'_>, begin: Span, cx: &Cx<'_>) -> Span {
    let Some(call) = block.send_node() else {
        return begin;
    };
    let first = code_of_line(begin, cx).start;
    let has_first = |argument: Node<'_>| {
        let span = argument.span();
        span.start <= first && first < span.end
    };
    let mut arguments = call.arguments().chain(block.arguments());
    if arguments.any(has_first) && is_inside_brackets(block, first, cx) {
        return call.selector().unwrap_or(call.span());
    }
    begin
}

/// More `(` and `[` than `)` and `]` precede it. The `(` of `a (b)` doesn't count, as in
/// RuboCop, and its `)` does.
fn is_inside_brackets(block: Node<'_>, offset: u32, cx: &Cx<'_>) -> bool {
    let before = Span::new(block.span().start, offset);
    let depth = cx.tokens_in(before).iter().map(|token| match token.kind {
        TokenKind::LeftParen | TokenKind::LeftArrayBracket | TokenKind::LeftIndexBracket => 1,
        TokenKind::RightParen | TokenKind::RightBracket => -1,
        _ => 0,
    });
    depth.sum::<i32>() > 0
}

/// The line that an offset is on, without its indentation.
fn code_of_line(at: Span, cx: &Cx<'_>) -> Span {
    let line = cx.source().line_span(cx.line(at.start));
    let code = cx.text(line).trim_start_matches(is_space);
    Span::new(line.end - code.len() as u32, line.end)
}

/// Its first line, and where that is.
fn describe(at: Span, cx: &Cx<'_>) -> String {
    let code = lines_of(cx.text(at)).next().unwrap_or_default();
    format!("`{code}` at {}, {}", cx.line(at.start), cx.column(at.start))
}
