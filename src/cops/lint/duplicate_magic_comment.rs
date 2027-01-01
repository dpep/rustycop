//! Adapted from RuboCop's `lint/duplicate_magic_comment.rb` (MIT, Copyright (c) Bozhidar
//! Batsov).

use crate::cops::support::magic_comment::{Magic, MagicComment, leading_comment_lines};
use crate::cops::support::range_help;
use crate::cops::support::util::has_word;
use crate::plugin::{Cop, CopDef, Cx, Interests};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/DuplicateMagicComment", |_| Ok(DuplicateMagicComment))
}

struct DuplicateMagicComment;

impl Cop for DuplicateMagicComment {
    fn interests(&self) -> Interests {
        Interests::new().tokens()
    }

    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        // Few files have two of one kind.
        let count = |word| leading_comment_lines(cx).filter(move |line| has_word(line, word));
        if ["coding", "frozen"].map(|word| count(word).nth(1)) == [None, None] {
            return;
        }
        let (mut has_encoding, mut has_frozen) = (false, false);
        for (line, text) in (1..).zip(leading_comment_lines(cx)) {
            let comment = MagicComment::parse(text);
            let was_there = if comment.is_specified(Magic::Encoding) {
                &mut has_encoding
            } else if comment.is_specified(Magic::FrozenStringLiteral) {
                &mut has_frozen
            } else {
                continue;
            };
            if std::mem::replace(was_there, true) {
                let at = cx.source().line_span(line);
                cx.offense_with_fix(at, "Duplicate magic comment detected.", |fixer, cx| {
                    fixer.remove(range_help::by_whole_lines_with_newline(cx, at));
                });
            }
        }
    }
}
