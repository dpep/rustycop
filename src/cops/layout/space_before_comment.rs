use crate::cops::support::util::is_space;
use crate::plugin::{Cop, CopDef, Cx, Interests};

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/SpaceBeforeComment", |_config| {
        Ok(SpaceBeforeComment)
    })
}

struct SpaceBeforeComment;

impl Cop for SpaceBeforeComment {
    fn interests(&self) -> Interests {
        Interests::new()
    }

    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        let text = cx.source().text().as_bytes();
        for comment in cx.comments() {
            let before = text[..comment.span.start as usize].last();
            // A byte order mark is the only thing that isn't a token.
            if before.is_none_or(|&byte| is_space(byte.into())) || comment.own_line {
                continue;
            }
            let is_first = cx.source().text()[..comment.span.start as usize] == *"\u{feff}";
            if !is_first {
                let message = "Put a space before an end-of-line comment.";
                cx.offense_with_fix(*comment, message, |fixer, _| {
                    fixer.insert_before(*comment, " ");
                });
            }
        }
    }
}
