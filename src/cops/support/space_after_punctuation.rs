//! A space after a comma or semicolon: RuboCop's `SpaceAfterPunctuation`. A cop that
//! uses it says `tokens()` in `interests`.

use crate::plugin::{CopConfig, Cx, TokenKind, Value};

pub struct SpaceAfterPunctuation {
    pub kind: TokenKind,
    pub name: &'static str,
    /// A `}` may follow, as the style of `braces` has no space before it.
    allows_brace: bool,
}

impl SpaceAfterPunctuation {
    /// `braces` is the cop that says whether there is a space before a `}`.
    pub fn new(kind: TokenKind, name: &'static str, braces: &str, config: &CopConfig) -> Self {
        let style = config.for_cop(braces);
        let style = style.get("EnforcedStyle").and_then(Value::as_str);
        Self {
            kind,
            name,
            allows_brace: style == Some("no_space"),
        }
    }

    pub fn check(&self, cx: &mut Cx<'_>) {
        let tokens = cx.tokens();
        for index in cx.token_places(self.kind) {
            let (token, Some(next)) = (tokens[index], tokens.get(index + 1)) else {
                break;
            };
            if next.span.start != token.span.end || self.may_follow(next.kind) {
                continue;
            }
            let message = format!("Space missing after {}.", self.name);
            cx.offense_with_fix(token, message, |fixer, cx| {
                fixer.replace(token, format!("{} ", cx.text(token)));
            });
        }
    }

    fn may_follow(&self, next: TokenKind) -> bool {
        match next {
            TokenKind::RightParen
            | TokenKind::RightBracket
            | TokenKind::Pipe
            | TokenKind::InterpolationEnd
            | TokenKind::Semicolon => true,
            TokenKind::RightBrace => self.allows_brace,
            _ => false,
        }
    }
}
