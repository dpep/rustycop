use crate::plugin::{Cop, CopDef, Cx, Interests, Span, TokenKind, Value};

pub(crate) fn def() -> CopDef {
    CopDef::new("Naming/AsciiIdentifiers", |config| {
        let constants = config.get("AsciiConstants").is_some_and(Value::is_truthy);
        Ok(AsciiIdentifiers {
            constants,
            old_parser: config.target_ruby() < (3, 3),
        })
    })
}

struct AsciiIdentifiers {
    /// Constants have to be ASCII as well.
    constants: bool,
    /// Below Ruby 3.3, RuboCop's tokens come from the parser gem, which has other types.
    old_parser: bool,
}

impl Cop for AsciiIdentifiers {
    fn interests(&self) -> Interests {
        Interests::new().tokens()
    }

    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        if cx.source().text().is_ascii() {
            return;
        }
        for index in cx.token_places(TokenKind::Identifier) {
            self.check(index, "identifiers", cx);
        }
        for index in cx.token_places(TokenKind::Constant) {
            // For the parser gem, constants start with an ASCII letter.
            if self.old_parser
                && !cx
                    .text(cx.tokens()[index])
                    .starts_with(|c: char| c.is_ascii())
            {
                self.check(index, "identifiers", cx);
            } else if self.constants {
                self.check(index, "constants", cx);
            }
        }
    }
}

impl AsciiIdentifiers {
    /// Reports the first characters that aren't ASCII.
    fn check<'a>(&self, index: usize, what: &str, cx: &mut Cx<'a>) {
        let token = cx.tokens()[index];
        let text = cx.text(token);
        let Some(from) = text.find(|c: char| !c.is_ascii()) else {
            return;
        };
        let before = index.checked_sub(1).map(|before| cx.tokens()[before]);
        if before.is_some_and(|before| before.kind == TokenKind::SymbolBegin) {
            return;
        }
        // RuboCop has a type of its own for `a?` and `a!`, but not where they are defined.
        if text.ends_with(['?', '!']) && !self.is_defined(index, cx) {
            return;
        }
        let rest = &text[from..];
        let size = rest.find(|c: char| c.is_ascii()).unwrap_or(rest.len());
        let start = token.span.start + from as u32;
        let at = Span::new(start, start + size as u32);
        cx.offense(at, format!("Use only ascii symbols in {what}."));
    }

    /// The name comes right after `def`, or for the parser gem after `def a.`, `alias` or
    /// `undef` and other names.
    fn is_defined(&self, index: usize, cx: &Cx<'_>) -> bool {
        use TokenKind::{Comma, Constant, Dot, Identifier};
        let before = cx.tokens()[..index].iter().rev();
        let mut before = before.skip_while(|token| {
            let is_name = matches!(token.kind, Comma | Constant | Dot | Identifier);
            self.old_parser && (is_name || cx.text(**token) == "self")
        });
        before.next().is_some_and(|token| {
            let code = cx.text(*token);
            code == "def" || self.old_parser && matches!(code, "alias" | "undef")
        })
    }
}
