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
            let next = after_heredocs(index + 1, tokens);
            let (Some(before), Some(&after)) = (before, tokens.get(next)) else {
                continue;
            };
            if before.kind != TokenKind::StringEnd
                || after.kind != TokenKind::StringBegin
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

/// The text of the heredocs on a line comes before the code of the next one.
fn after_heredocs(mut index: usize, tokens: &[Token]) -> usize {
    let is_text = |token: &Token| {
        matches!(
            token.kind,
            TokenKind::StringContent | TokenKind::InterpolationBegin | TokenKind::HeredocEnd
        )
    };
    while tokens.get(index).is_some_and(is_text) {
        let mut rest = tokens[index..].iter();
        let end = rest.position(|token| token.kind == TokenKind::HeredocEnd);
        index += end.map_or(1, |end| end + 1);
    }
    index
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
