use crate::cops::support::space_after_punctuation::SpaceAfterPunctuation;
use crate::plugin::{Cop, CopDef, Cx, Interests, TokenKind};

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/SpaceAfterSemicolon", |config| {
        Ok(SpaceAfterSemicolon(SpaceAfterPunctuation::new(
            TokenKind::Semicolon,
            "semicolon",
            "Layout/SpaceInsideBlockBraces",
            config,
        )))
    })
}

struct SpaceAfterSemicolon(SpaceAfterPunctuation);

impl Cop for SpaceAfterSemicolon {
    fn interests(&self) -> Interests {
        Interests::new().tokens()
    }

    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        self.0.check(cx);
    }
}
