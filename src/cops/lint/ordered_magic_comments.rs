//! Adapted from RuboCop's `lint/ordered_magic_comments.rb` (MIT, Copyright (c) Bozhidar
//! Batsov).

use crate::cops::support::magic_comment::{Magic, MagicComment, leading_comment_lines};
use crate::cops::support::util::has_word;
use crate::plugin::{Cop, CopDef, Cx, Interests};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/OrderedMagicComments", |_| Ok(OrderedMagicComments))
}

struct OrderedMagicComments;

impl Cop for OrderedMagicComments {
    fn interests(&self) -> Interests {
        Interests::new().tokens()
    }

    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        // Few files have an encoding.
        if !leading_comment_lines(cx).any(|line| has_word(line, "coding")) {
            return;
        }
        let mut other = None;
        for (line, text) in (1..).zip(leading_comment_lines(cx)) {
            let comment = MagicComment::parse(text);
            if comment.is_specified(Magic::Encoding) {
                if let Some(other) = other {
                    self.report(line, other, cx);
                }
                return;
            }
            if text.starts_with('#') && comment.is_any() {
                other = Some(line);
            }
        }
    }
}

impl OrderedMagicComments {
    fn report(&self, encoding: u32, other: u32, cx: &mut Cx<'_>) {
        let message = "The encoding magic comment should precede all other magic comments.";
        let [encoding, other] = [encoding, other].map(|line| cx.source().line_span(line));
        cx.offense_with_fix(encoding, message, |fixer, cx| {
            fixer.replace(encoding, cx.text(other));
            fixer.replace(other, cx.text(encoding));
        });
    }
}
