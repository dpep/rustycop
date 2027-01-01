use crate::cops::support::space_before_punctuation::SpaceBeforePunctuation;
use crate::plugin::{Cop, CopDef, Cx, Interests, TokenKind};

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/SpaceBeforeSemicolon", |config| {
        Ok(SpaceBeforeSemicolon(SpaceBeforePunctuation::new(
            TokenKind::Semicolon,
            "semicolon",
            config,
        )))
    })
}

struct SpaceBeforeSemicolon(SpaceBeforePunctuation);

impl Cop for SpaceBeforeSemicolon {
    fn interests(&self) -> Interests {
        Interests::new().tokens()
    }

    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        self.0.check(cx);
    }
}
