//! Tokens as RuboCop has them, where that differs from ours: strings and symbols can
//! be one token, and some tokens are out of order. A cop that uses these says
//! `tokens()` in `interests`.

use crate::plugin::{Cx, Span, Token, TokenKind};

/// RuboCop's token that starts at `tokens[index]`, and the index after it.
pub fn token_at(cx: &Cx<'_>, tokens: &[Token], index: usize) -> (Span, usize) {
    let token = tokens[index];
    let kind = |n: usize| tokens.get(index + n).map(|token| token.kind);
    let parts = match token.kind {
        TokenKind::SymbolBegin => match kind(1) {
            None
            | Some(
                TokenKind::StringContent | TokenKind::InterpolationBegin | TokenKind::StringEnd,
            ) => 1,
            _ => 2,
        },
        TokenKind::StringBegin => match (cx.text(token), kind(1), kind(2)) {
            ("'" | "\"", Some(TokenKind::StringEnd), _) => 2,
            (quote, Some(TokenKind::StringContent), Some(TokenKind::StringEnd))
                if is_one_token(quote, cx.text(tokens[index + 1])) =>
            {
                3
            }
            _ => 1,
        },
        TokenKind::Number if cx.text(token).starts_with('+') => {
            let start = token.span.start;
            return (Span::new(start, start + 1), index + 1);
        }
        _ => 1,
    };
    let last = tokens[index + parts - 1];
    (token.span.to(last.span), index + parts)
}

/// `simplify_string?`
fn is_one_token(quote: &str, content: &str) -> bool {
    let ends_in_backslash = |line: &str| {
        let backslashes = line.bytes().rev().take_while(|&byte| byte == b'\\').count();
        backslashes % 2 == 1
    };
    match quote {
        "'" => !content.contains('\n'),
        "\"" => {
            let mut lines = content.split('\n');
            lines.next_back();
            lines.all(ends_in_backslash)
        }
        _ => false,
    }
}

/// Where RuboCop's last token starts. A newline comes after the comments on the lines
/// below it.
pub fn last_token_start(tokens: &[Token], cx: &Cx<'_>) -> Option<u32> {
    let last = tokens.last()?;
    let comments = tokens.iter().rev();
    let comments = comments
        .take_while(|token| token.kind == TokenKind::Comment)
        .count();
    let code = &tokens[..tokens.len() - comments];
    match (code.last(), tokens.get(code.len())) {
        (Some(newline), Some(comment))
            if newline.kind == TokenKind::Newline && !cx.text(*comment).starts_with('=') =>
        {
            Some(newline.span.start)
        }
        _ => Some(last.span.start),
    }
}
