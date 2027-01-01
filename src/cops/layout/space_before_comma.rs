use crate::cops::support::space_before_punctuation::SpaceBeforePunctuation;
use crate::plugin::{Cop, CopDef, Cx, Interests, TokenKind};

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/SpaceBeforeComma", |config| {
        Ok(SpaceBeforeComma(SpaceBeforePunctuation::new(
            TokenKind::Comma,
            "comma",
            config,
        )))
    })
}

struct SpaceBeforeComma(SpaceBeforePunctuation);

impl Cop for SpaceBeforeComma {
    fn interests(&self) -> Interests {
        Interests::new().tokens()
    }

    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        self.0.check(cx);
    }
}
