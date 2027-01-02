//! Adapted from RuboCop's `style/empty_heredoc.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::heredoc;
use crate::cops::support::range_help::by_whole_lines_with_newline;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Part, Value};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/EmptyHeredoc", |config| {
        let strings = config.for_cop("Style/StringLiterals");
        let style = strings.get("EnforcedStyle").and_then(Value::as_str);
        let is_double = config.is_enabled("Style/StringLiterals") && style == Some("double_quotes");
        Ok(EmptyHeredoc {
            literal: if is_double { "\"\"" } else { "''" },
        })
    })
}

struct EmptyHeredoc {
    literal: &'static str,
}

impl Cop for EmptyHeredoc {
    fn interests(&self) -> Interests {
        Interests::new()
    }

    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        for heredoc in heredoc::all(cx).filter(|it| it.kind() != Kind::Xstr) {
            let (Some(body), Some(end)) = (
                heredoc.loc(Part::HeredocBody),
                heredoc.loc(Part::HeredocEnd),
            ) else {
                continue;
            };
            if !body.is_empty() {
                continue;
            }
            let message = "Use an empty string literal instead of heredoc.";
            cx.offense_with_fix(heredoc, message, |fixer, cx| {
                fixer.replace(heredoc, self.literal);
                fixer.remove(by_whole_lines_with_newline(cx, body));
                fixer.remove(by_whole_lines_with_newline(cx, end));
            });
        }
    }
}
