use crate::cops::support::parser_tokens::{LineToken, line_tokens};
use crate::cops::support::util::same_line;
use crate::plugin::{Cop, CopDef, Cx, Fixer, Interests, Kind, Node, Part, Span, TokenKind, Value};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/Semicolon", |config| {
        let separators = config.get("AllowAsExpressionSeparator");
        Ok(Semicolon {
            allows_separators: separators.is_some_and(Value::is_truthy),
        })
    })
}

struct Semicolon {
    allows_separators: bool,
}

const MESSAGE: &str = "Do not use semicolons to terminate expressions.";

impl Cop for Semicolon {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Begin]).tokens()
    }

    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        let mut lines: Vec<u32> = semicolons(cx).map(|at| cx.line(at.start)).collect();
        lines.dedup();
        for line in lines {
            check_line(line, cx);
        }
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if !self.allows_separators && semicolons(cx).any(|at| node.span().contains(at)) {
            check_separators(node, cx);
        }
    }
}

fn semicolons<'a>(cx: &Cx<'a>) -> impl Iterator<Item = Span> + use<'a> {
    let tokens = cx.tokens();
    let places = cx.token_places(TokenKind::Semicolon);
    places.map(|place| tokens[place].span)
}

/// `check_for_line_terminator_or_opener`
fn check_line(line: u32, cx: &mut Cx<'_>) {
    let tokens = line_tokens(cx, line);
    let Some((at, is_last)) = semicolon_to_remove(&tokens) else {
        return;
    };
    let semicolon = tokens[at].span;
    let before = at.checked_sub(1).map(|before| tokens[before]);
    let before = before.filter(|_| is_last);
    cx.offense_with_fix(semicolon, MESSAGE, |fixer, cx| {
        match before.map(|token| (token.kind, token.span)) {
            Some((TokenKind::Range, at)) => {
                // An endless range would go on to the next line.
                let ranges = [Kind::Irange, Kind::Erange];
                if let Some(range) = first_over(at, cx, |node| ranges.contains(&node.kind())) {
                    fixer.wrap(range, "(", ")");
                }
            }
            Some((TokenKind::Label, at)) => {
                // So would a label without its value.
                let pair = first_over(at, cx, |node| {
                    node.kind() == Kind::Pair && node.is_value_omission()
                });
                if let Some(call) = pair.and_then(Node::parent).and_then(Node::parent) {
                    add_parentheses(fixer, call);
                }
            }
            _ => {}
        }
        fixer.remove(semicolon);
    });
}

/// `semicolon_position`, and whether it is the last token.
fn semicolon_to_remove(tokens: &[LineToken<'_>]) -> Option<(usize, bool)> {
    let is = |at: usize, kind| tokens.get(at).is_some_and(|token| token.kind == kind);
    let from_end = |n: usize| tokens.len().checked_sub(n);
    let is_near_end = |n, kind| from_end(n).is_some_and(|at| is(at, kind));
    let opens_block = |at| is(at, TokenKind::LeftBlockBrace);
    let semicolon = TokenKind::Semicolon;
    if is_near_end(1, semicolon) {
        return Some((tokens.len() - 1, true));
    }
    let at = if is(0, semicolon) {
        0
    } else if is_near_end(2, TokenKind::RightBrace) && is_near_end(3, semicolon) {
        from_end(3)?
    } else if is(2, semicolon) && (opens_block(1) || is(1, TokenKind::InterpolationBegin)) {
        2
    } else if is(3, semicolon) && opens_block(2) && is_lambda_body(tokens, 2) {
        3
    } else if is_near_end(3, TokenKind::InterpolationEnd) && is_near_end(4, semicolon) {
        from_end(4)?
    } else {
        return None;
    };
    Some((at, false))
}

/// The parser has another type for the brace of a `->`, which comes after its
/// parameters. They are all on the line, as the brace is one of its first tokens.
fn is_lambda_body(tokens: &[LineToken<'_>], brace: usize) -> bool {
    tokens[..brace]
        .iter()
        .any(|token| token.kind == TokenKind::Lambda)
}

/// Semicolons on the lines on which two or more of a node's expressions end.
fn check_separators<'a>(node: Node<'a>, cx: &mut Cx<'a>) {
    let mut lines: Vec<u32> = node.children().map(Node::last_line).collect();
    lines.sort_unstable();
    for lines in lines
        .chunk_by(|a, b| a == b)
        .filter(|lines| lines.len() > 1)
    {
        let on_line = semicolons(cx).filter(|at| cx.line(at.start) == lines[0]);
        for semicolon in on_line.collect::<Vec<_>>() {
            cx.offense_with_fix(semicolon, MESSAGE, |fixer, cx| {
                if !is_after_heredoc(semicolon, cx) {
                    fixer.replace(semicolon, "\n");
                }
            });
        }
    }
}

/// A newline there would move the rest of the line into the heredoc's text.
fn is_after_heredoc(semicolon: Span, cx: &Cx<'_>) -> bool {
    let strings = [Kind::Str, Kind::Dstr, Kind::Xstr];
    let mut nodes = cx.root().into_iter().flat_map(Node::descendants);
    nodes.any(|node| {
        strings.contains(&node.kind())
            && node.is_heredoc()
            && same_line(cx, node.span().at_start(), semicolon)
            && node.span().end <= semicolon.start
    })
}

fn first_over<'a>(at: Span, cx: &Cx<'a>, is_wanted: impl Fn(Node<'a>) -> bool) -> Option<Node<'a>> {
    let mut nodes = cx.root().into_iter().flat_map(Node::each_node);
    nodes.find(|node| is_wanted(*node) && node.span().overlaps(at))
}

fn add_parentheses(fixer: &mut Fixer, call: Node<'_>) {
    let name = match call.kind() {
        Kind::Super | Kind::Yield => call.loc(Part::Keyword),
        _ => call.loc(Part::Selector),
    };
    if let (Some(name), Some(first), Some(last)) =
        (name, call.first_argument(), call.last_argument())
    {
        fixer.replace(Span::new(name.end, first.span().start), "(");
        fixer.insert_after(last, ")");
    }
}
