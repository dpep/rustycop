use crate::cops::support::lines::{blank_lines, line_start};
use crate::cops::support::util::is_space;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span, TokenKind};

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/EmptyLinesAroundArguments", |_config| {
        Ok(EmptyLinesAroundArguments)
    })
}

struct EmptyLinesAroundArguments;

impl Cop for EmptyLinesAroundArguments {
    fn interests(&self) -> Interests {
        Interests::new().tokens()
    }

    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        // Every call would have to be looked at, and there are few such places.
        let starts = code_after_empty_lines(cx);
        if starts.is_empty() {
            return;
        }
        let nodes = cx.root().into_iter().flat_map(Node::each_node);
        let calls = nodes.filter(|node| node.is_any(Kind::CALL) && node.has_arguments());
        calls.for_each(|call| check(call, &starts, cx));
    }
}

/// Where code comes after empty lines and may be an argument, or end the arguments.
fn code_after_empty_lines(cx: &Cx<'_>) -> Vec<u32> {
    let tokens = cx.tokens();
    let mut starts = Vec::new();
    for line in blank_lines(cx) {
        let next = tokens.partition_point(|token| token.span.start <= line.end);
        let mut before = tokens[..next]
            .iter()
            .filter(|token| token.kind != TokenKind::Comment)
            .rev()
            .peekable();
        // A heredoc's text comes after the line that it belongs to.
        let has_heredoc = before
            .next_if(|token| token.kind == TokenKind::HeredocEnd)
            .is_some();
        let before = before.find(|token| !has_heredoc || token.kind != TokenKind::StringContent);
        // A statement starts after these, or a string goes on.
        let is_elsewhere = before.is_none_or(|token| {
            matches!(
                token.kind,
                TokenKind::Newline
                    | TokenKind::Semicolon
                    | TokenKind::LeftBlockBrace
                    | TokenKind::Pipe
                    | TokenKind::StringContent
            )
        });
        let Some(after) = tokens.get(next) else {
            break;
        };
        let closes = matches!(after.kind, TokenKind::RightParen | TokenKind::RightBracket);
        if (closes || !is_elsewhere) && starts.last() != Some(&after.span.start) {
            starts.push(after.span.start);
        }
    }
    starts
}

fn check<'a>(node: Node<'a>, starts: &[u32], cx: &mut Cx<'a>) {
    let arguments = node.arguments().map(|argument| argument.span());
    for at in arguments.chain(node.loc(Part::End)) {
        if starts.binary_search(&at.start).is_err() || !follows_empty_line(cx, at.start) {
            continue;
        }
        if is_called_on_another_line(node, cx) {
            return;
        }
        let line = line_start(cx, at.start);
        let empty = Span::new(line_start(cx, line - 1), line);
        let message = "Empty line detected around arguments.";
        cx.offense_with_fix(empty, message, |fixer, _| fixer.remove(empty));
    }
}

/// Whether two line breaks are in the whitespace before an offset.
fn follows_empty_line(cx: &Cx<'_>, offset: u32) -> bool {
    let text = &cx.source().text().as_bytes()[..offset as usize];
    let space = text.iter().rev().take_while(|&&byte| is_space(byte.into()));
    space.filter(|&&byte| byte == b'\n').nth(1).is_some()
}

/// The receiver ends on another line than the method's name.
fn is_called_on_another_line(node: Node<'_>, cx: &Cx<'_>) -> bool {
    let Some(receiver) = node.receiver() else {
        return false;
    };
    let between = |name: Span| cx.text(Span::new(receiver.span().end, name.start));
    let name = node.loc(Part::Selector);
    name.is_none_or(|name| between(name).contains('\n'))
}
