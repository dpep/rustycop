//! Adapted from RuboCop's `style/encoding.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::magic_comment::{Magic, MagicComment};
use crate::cops::support::range_help::{Side, Space, with_surrounding_space};
use crate::cops::support::source_lines::is_blank;
use crate::plugin::{Cop, CopDef, Cx, Interests};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/Encoding", |_| Ok(Encoding))
}

struct Encoding;

impl Cop for Encoding {
    fn interests(&self) -> Interests {
        Interests::new()
    }

    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        for (number, line) in cx.source().code_lines() {
            let line = cx.text(line);
            if line.starts_with("#!") {
                continue;
            }
            let comment = MagicComment::parse(line);
            if !comment.is_valid() {
                return;
            }
            let encoding = comment.value(Magic::Encoding);
            if !encoding.is_some_and(|encoding| encoding.eq_ignore_ascii_case("utf-8")) {
                continue;
            }
            let at = cx.source().line_span(number);
            cx.offense_with_fix(at, "Unnecessary utf-8 encoding comment.", |fixer, cx| {
                let rest = comment.without(Magic::Encoding);
                if is_blank(&rest) {
                    let side = Side::Right;
                    let space = Space {
                        side,
                        ..Space::default()
                    };
                    fixer.remove(with_surrounding_space(cx, at, space));
                } else {
                    fixer.replace(at, rest);
                }
            });
        }
    }
}
