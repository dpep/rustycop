use crate::cops::support::parser_tokens::token_before;
use crate::cops::support::util::same_line;
use crate::plugin::{Cop, CopDef, Cx, Interests, TokenKind};

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/SpaceBeforeComment", |_config| {
        Ok(SpaceBeforeComment)
    })
}

struct SpaceBeforeComment;

impl Cop for SpaceBeforeComment {
    fn interests(&self) -> Interests {
        Interests::new().tokens()
    }

    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        let tokens = cx.tokens();
        for index in cx
            .token_places(TokenKind::Comment)
            .filter(|&index| index > 0)
        {
            let comment = tokens[index];
            let before = token_before(cx, tokens, index);
            if before.end == comment.span.start && same_line(cx, before, comment) {
                let message = "Put a space before an end-of-line comment.";
                cx.offense_with_fix(comment, message, |fixer, _| {
                    fixer.insert_before(comment, " ");
                });
            }
        }
    }
}
