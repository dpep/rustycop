//! No space before a comma or semicolon: RuboCop's `SpaceBeforePunctuation`. A cop that
//! uses it says `tokens()` in `interests`.

use super::parser_tokens::token_before;
use crate::plugin::{CopConfig, Cx, Span, TokenKind, Value};

pub struct SpaceBeforePunctuation {
    kind: TokenKind,
    name: &'static str,
    after_brace: bool,
    after_paren: bool,
}

impl SpaceBeforePunctuation {
    pub fn new(kind: TokenKind, name: &'static str, config: &CopConfig) -> Self {
        let braces = config.for_cop("Layout/SpaceInsideBlockBraces");
        let braces = braces.get("EnforcedStyle").and_then(Value::as_str);
        let parens = config.for_cop("Layout/SpaceInsideParens");
        let parens = parens.get("EnforcedStyle").and_then(Value::as_str);
        Self {
            kind,
            name,
            after_brace: braces.is_none_or(|style| style == "space"),
            after_paren: config.is_enabled("Layout/SpaceInsideParens")
                && matches!(parens, Some("space" | "compact")),
        }
    }

    pub fn check(&self, cx: &mut Cx<'_>) {
        let tokens = cx.tokens();
        for index in cx.token_places(self.kind) {
            let Some(before) = index.checked_sub(1).map(|before| tokens[before]) else {
                continue;
            };
            let space = Span::new(before.span.end, tokens[index].span.start);
            let is_wanted = match before.kind {
                TokenKind::LeftBlockBrace => self.after_brace,
                TokenKind::LeftParen => self.after_paren,
                _ => false,
            };
            if space.is_empty()
                || is_wanted
                || cx
                    .text(token_before(cx, tokens, index).to(space))
                    .contains('\n')
            {
                continue;
            }
            let message = format!("Space found before {}.", self.name);
            cx.offense_with_fix(space, message, |fixer, _| fixer.remove(space));
        }
    }
}
