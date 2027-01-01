use crate::cops::support::parser_tokens::token_at;
use crate::plugin::{Cop, CopDef, Cx, Interests, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/LeadingEmptyLines", |_config| Ok(LeadingEmptyLines))
}

struct LeadingEmptyLines;

impl Cop for LeadingEmptyLines {
    fn interests(&self) -> Interests {
        Interests::new().tokens()
    }

    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        let tokens = cx.tokens();
        let Some(first) = tokens.first() else {
            return;
        };
        let before = Span::new(0, first.span.start);
        if !cx.text(before).contains('\n') {
            return;
        }
        let (token, _) = token_at(cx, tokens, 0);
        let message = "Unnecessary blank line at the beginning of the source.";
        cx.offense_with_fix(token, message, |fixer, _| fixer.remove(before));
    }
}
