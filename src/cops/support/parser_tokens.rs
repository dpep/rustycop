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
        TokenKind::Number if cx.text(token).starts_with(['+', '-']) => {
            let start = token.span.start;
            return (Span::new(start, start + 1), index + 1);
        }
        _ => 1,
    };
    let last = tokens[index + parts - 1];
    (token.span.to(last.span), index + parts)
}

/// RuboCop's token that ends before `tokens[index]`, for an index that isn't the first.
pub fn token_before(cx: &Cx<'_>, tokens: &[Token], index: usize) -> Span {
    let parts = [3, 2].into_iter().filter(|&parts| parts <= index);
    let starts = parts.map(|parts| index - parts);
    let wider = starts
        .map(|start| token_at(cx, tokens, start))
        .find(|&(_, next)| next == index);
    wider.map_or(tokens[index - 1].span, |(token, _)| token)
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

/// A token that RuboCop has on a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LineToken<'a> {
    pub span: Span,
    pub kind: TokenKind,
    /// With `kind`, this tells the types of the parser gem's tokens apart.
    pub detail: &'a str,
}

/// RuboCop's tokens that start on a line, in its order: `tokens.group_by(&:line)`.
pub fn line_tokens<'a>(cx: &Cx<'a>, line: u32) -> Vec<LineToken<'a>> {
    let tokens = cx.tokens();
    let at = cx.source().line_span(line);
    let first = tokens.partition_point(|token| token.span.start < at.start);
    let end = tokens.partition_point(|token| token.span.start <= at.end);
    let mut found = Vec::with_capacity(end - first + 1);
    let mut index = first;
    // A string that is one token can start on a line above.
    for start in first.saturating_sub(2)..first {
        index = index.max(token_at(cx, tokens, start).1);
    }
    if index == first
        && let Some(before) = first.checked_sub(1).map(|before| tokens[before])
        && before.kind == TokenKind::StringContent
        && before.span.end > at.start
    {
        let rest = Span::new(at.start, before.span.end.min(at.end + 1));
        push(rest, before.kind, false, cx, &mut found);
    }
    while index < end {
        let (kind, previous) = (tokens[index].kind, index);
        let (mut span, next) = token_at(cx, tokens, index);
        index = next;
        match kind {
            TokenKind::StringContent => span.end = span.end.min(at.end + 1),
            TokenKind::WordSeparator => {
                if previous > 0 && tokens[previous - 1].kind == TokenKind::PercentArrayBegin {
                    continue;
                }
                let text = cx.text(span);
                let size = text.find('\n').map_or(text.len(), |newline| match newline {
                    0 => 1,
                    _ => newline,
                });
                span.end = span.start + size as u32;
            }
            TokenKind::StringEnd if is_array_end(previous, tokens) => {
                push(
                    span.at_start(),
                    TokenKind::WordSeparator,
                    false,
                    cx,
                    &mut found,
                );
            }
            TokenKind::RegexpEnd => {
                let slash = Span::new(span.start, span.start + 1);
                push(slash, TokenKind::StringEnd, false, cx, &mut found);
                span.start += 1;
            }
            TokenKind::Number if cx.text(tokens[previous]).starts_with(['+', '-']) => {
                let sign = Span::new(span.start, span.start + 1);
                push(sign, TokenKind::Number, true, cx, &mut found);
                span = Span::new(span.start + 1, tokens[previous].span.end);
            }
            _ => {}
        }
        let kind = match kind {
            TokenKind::StringBegin if next > previous + 1 => TokenKind::StringContent,
            kind => kind,
        };
        let is_sign = kind == TokenKind::PrefixOperator
            && matches!(cx.text(span), "-" | "+")
            && tokens
                .get(next)
                .is_some_and(|next| next.kind == TokenKind::Number);
        let kind = if is_sign { TokenKind::Number } else { kind };
        push(span, kind, is_sign || next > previous + 1, cx, &mut found);
    }
    found
}

/// It ends a percent array whose last word has no space after it.
fn is_array_end(index: usize, tokens: &[Token]) -> bool {
    let mut before = tokens[..index].iter().rev().map(|token| token.kind);
    if before.next() == Some(TokenKind::WordSeparator) {
        return false;
    }
    let mut depth = 0;
    for kind in tokens[..index].iter().rev().map(|token| token.kind) {
        match kind {
            TokenKind::InterpolationEnd => depth += 1,
            TokenKind::InterpolationBegin => depth -= 1,
            _ if depth > 0 => {}
            TokenKind::WordSeparator | TokenKind::PercentArrayBegin => return true,
            TokenKind::StringContent => {}
            _ => return false,
        }
    }
    false
}

/// `is_whole`: a string or symbol with its delimiters, or a number's sign.
fn push<'a>(
    span: Span,
    kind: TokenKind,
    is_whole: bool,
    cx: &Cx<'a>,
    found: &mut Vec<LineToken<'a>>,
) {
    let code = cx.text(span);
    let before = found.last();
    let follows =
        |kind, detail| before.is_some_and(|before| before.kind == kind && before.detail == detail);
    let ends_value =
        before.is_some_and(|before| before.span.end == span.start && before.may_be_called());
    let detail = match kind {
        TokenKind::StringContent | TokenKind::SymbolBegin if is_whole => "whole",
        // As Prism has it. Parser has `def a.b?` and `alias a? b?` without the "?" too.
        TokenKind::Identifier
            if code.ends_with(['?', '!']) && !follows(TokenKind::Keyword, "def") =>
        {
            "?"
        }
        TokenKind::ColonColon if !ends_value => "first",
        TokenKind::LeftParen
            if !ends_value
                && !follows(TokenKind::Lambda, "")
                && !is_defined_name(found)
                && !is_defined_name(&found[..found.len().saturating_sub(1)]) =>
        {
            "first"
        }
        TokenKind::Variable => match code.as_bytes() {
            [b'@', b'@', ..] => "@@",
            [b'@', ..] => "@",
            [b'$', b'1'..=b'9', ..] => "$1",
            [b'$', b'&' | b'`' | b'\'' | b'+'] => "$&",
            _ => "$",
        },
        TokenKind::Number if is_whole => "sign",
        TokenKind::Number => match code.as_bytes() {
            [.., b'i'] => "i",
            [.., b'r'] => "r",
            [b'0', b'x' | b'X', ..] => "",
            _ if code.contains(['.', 'e', 'E']) => ".",
            _ => "",
        },
        TokenKind::PercentArrayBegin => &code[..2],
        TokenKind::Keyword
        | TokenKind::ModifierKeyword
        | TokenKind::Operator
        | TokenKind::PrefixOperator
        | TokenKind::Range
        | TokenKind::BeginlessRange => code,
        _ => "",
    };
    let kind = match kind {
        TokenKind::HeredocBegin => TokenKind::StringBegin,
        TokenKind::HeredocEnd => TokenKind::StringEnd,
        kind => kind,
    };
    found.push(LineToken { span, kind, detail });
}

/// What comes next is the name of a method definition.
fn is_defined_name(before: &[LineToken<'_>]) -> bool {
    match before {
        [.., def, _, dot] if dot.kind == TokenKind::Dot => def.detail == "def",
        [.., def] => def.detail == "def",
        [] => false,
    }
}

impl LineToken<'_> {
    /// A `(` or `::` right after it goes with it.
    fn may_be_called(&self) -> bool {
        match self.kind {
            TokenKind::Keyword => matches!(
                self.detail,
                "defined?"
                    | "super"
                    | "yield"
                    | "not"
                    | "self"
                    | "end"
                    | "nil"
                    | "true"
                    | "false"
                    | "__FILE__"
                    | "__LINE__"
                    | "__ENCODING__"
            ),
            TokenKind::Identifier
            | TokenKind::Constant
            | TokenKind::Variable
            | TokenKind::Number
            | TokenKind::Character
            // Of a heredoc, as its text comes elsewhere.
            | TokenKind::StringBegin
            | TokenKind::StringEnd
            | TokenKind::RegexpEnd
            | TokenKind::SymbolBegin
            | TokenKind::RightParen
            | TokenKind::RightBracket
            | TokenKind::RightBrace
            | TokenKind::Lambda
            | TokenKind::Dot
            | TokenKind::SafeNavigation
            | TokenKind::ColonColon => true,
            TokenKind::StringContent => self.detail == "whole",
            _ => false,
        }
    }

    pub fn has_type_of(&self, other: &LineToken<'_>) -> bool {
        self.kind == other.kind && self.detail == other.detail
    }
}
