//! Adapted from RuboCop's `naming/heredoc_delimiter_case.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::heredoc;
use crate::cops::support::util::is_space;
use crate::plugin::{Cop, CopDef, Cx, Interests, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Naming/HeredocDelimiterCase", |config| {
        let styles = [("lowercase", false), ("uppercase", true)];
        let style = EnforcedStyle::new(config, &styles)?;
        Ok(HeredocDelimiterCase {
            is_upper: style.chosen(),
        })
    })
}

struct HeredocDelimiterCase {
    is_upper: bool,
}

impl Cop for HeredocDelimiterCase {
    fn interests(&self) -> Interests {
        Interests::new()
    }

    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        for heredoc in heredoc::all(cx) {
            let (Some(body), Some(end)) = (
                heredoc.loc(Part::HeredocBody),
                heredoc.loc(Part::HeredocEnd),
            ) else {
                continue;
            };
            let delimiter = cx.text(end).trim_matches(is_space);
            let wanted = self.cased(delimiter);
            let mut lines = cx.text(body).split('\n');
            if delimiter == wanted || lines.any(|line| line.trim_matches(is_space) == wanted) {
                continue;
            }
            let style = if self.is_upper {
                "uppercase"
            } else {
                "lowercase"
            };
            cx.offense_with_fix(
                end,
                format!("Use {style} heredoc delimiters."),
                |fixer, cx| {
                    fixer.replace(heredoc, self.cased(heredoc.source()));
                    fixer.replace(end, self.cased(cx.text(end)));
                },
            );
        }
    }
}

impl HeredocDelimiterCase {
    fn cased(&self, text: &str) -> String {
        if self.is_upper {
            return text.to_uppercase();
        }
        // Unlike `str::to_lowercase`, Ruby has no rule of its own for a final sigma.
        text.chars().flat_map(char::to_lowercase).collect()
    }
}
