use crate::cops::support::parser_tokens::token_at;
use crate::cops::support::range_help::{Side, Space, with_surrounding_space};
use crate::cops::support::util::same_line;
use crate::plugin::{Cop, CopDef, Cx, Interests, Token, TokenKind};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/LineEndConcatenation", |_config| {
        Ok(LineEndConcatenation)
    })
}

struct LineEndConcatenation;

impl Cop for LineEndConcatenation {
    fn interests(&self) -> Interests {
        Interests::new().tokens()
    }

    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        let tokens = cx.tokens();
        for index in cx.token_places(TokenKind::Operator) {
            let operator = tokens[index];
            let before = index.checked_sub(1).map(|before| tokens[before]);
            let Some(before) = before.filter(|before| before.kind == TokenKind::StringEnd) else {
                continue;
            };
            let next = next_in_code(index, cx);
            let Some(&after) = tokens.get(next) else {
                continue;
            };
            if after.kind != TokenKind::StringBegin
                || !matches!(cx.text(operator), "+" | "<<")
                || !matches!(cx.text(before), "'" | "\"")
                || !matches!(cx.text(after), "'" | "\"")
                || same_line(cx, operator, after)
                || !may_be_followed(next, cx)
            {
                continue;
            }
            let message = format!(
                "Use `\\` instead of `{}` to concatenate multiline strings.",
                cx.text(operator)
            );
            cx.offense_with_fix(operator, message, |fixer, cx| {
                let space = Space {
                    side: Side::Right,
                    newlines: false,
                    ..Space::default()
                };
                let mut at = with_surrounding_space(cx, operator, space);
                if cx.source().text()[at.end as usize..].starts_with('\\') {
                    at.end += 1;
                }
                fixer.replace(at, "\\");
            });
        }
    }
}

/// The token after an operator, without the text of the heredocs that begin on its line.
/// By their ends, as Prism can leave out the first tokens of a text.
fn next_in_code(operator: usize, cx: &Cx<'_>) -> usize {
    let tokens = cx.tokens();
    let line = |token: &Token| cx.line(token.span.start);
    let on_line = |token: &&Token| line(token) == line(&tokens[operator]);
    let next = operator + 1;
    if tokens.get(next).is_some_and(|next| on_line(&next)) {
        return next;
    }
    let before = tokens[..operator].iter().rev().take_while(on_line);
    let mut open = before
        .filter(|token| token.kind == TokenKind::HeredocBegin)
        .count();
    let mut next = next;
    while open > 0
        && let Some(token) = tokens.get(next)
    {
        match token.kind {
            TokenKind::HeredocBegin => open += 1,
            TokenKind::HeredocEnd => open -= 1,
            _ => {}
        }
        next += 1;
    }
    next
}

/// What comes after a string binds no tighter than the operator before it:
/// `eligible_next_successor?`.
fn may_be_followed(string: usize, cx: &Cx<'_>) -> bool {
    let tokens = cx.tokens();
    let (_, mut index) = token_at(cx, tokens, string);
    let mut open = u32::from(index == string + 1);
    while open > 0 {
        let Some(token) = tokens.get(index) else {
            return false;
        };
        let (_, next) = token_at(cx, tokens, index);
        // As in RuboCop, the end of a regexp or a percent array counts, and not its start.
        match token.kind {
            TokenKind::StringBegin if next == index + 1 => open += 1,
            TokenKind::StringEnd | TokenKind::RegexpEnd => open -= 1,
            _ => {}
        }
        index = next;
    }
    tokens.get(index).is_none_or(|next| match next.kind {
        TokenKind::Dot | TokenKind::LeftIndexBracket => false,
        TokenKind::Operator => !matches!(cx.text(*next), "*" | "%"),
        _ => true,
    })
}
