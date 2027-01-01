use crate::cops::support::parser_tokens::token_at;
use crate::cops::support::range_help::{Side, Space, with_surrounding_space};
use crate::plugin::{Cop, CopDef, Cx, Interests, Span, TokenKind};

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/InitialIndentation", |_config| {
        Ok(InitialIndentation)
    })
}

struct InitialIndentation;

impl Cop for InitialIndentation {
    fn interests(&self) -> Interests {
        Interests::new().tokens()
    }

    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        let tokens = cx.tokens();
        let code = tokens
            .iter()
            .position(|token| token.kind != TokenKind::Comment);
        let Some(first) = code else {
            return;
        };
        let start = tokens[first].span.start;
        let side = Space {
            side: Side::Left,
            newlines: false,
            ..Space::default()
        };
        let spaced = with_surrounding_space(cx, Span::new(start, start), side);
        if spaced.is_empty() {
            return;
        }
        let (token, _) = token_at(cx, tokens, first);
        let message = "Indentation of first line in file detected.";
        cx.offense_with_fix(token, message, |fixer, _| fixer.remove(spaced));
    }
}
