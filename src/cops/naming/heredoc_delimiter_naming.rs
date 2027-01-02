//! Adapted from RuboCop's `naming/heredoc_delimiter_naming.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::allowed_pattern::patterns_of;
use crate::cops::support::heredoc;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Part, RubyRegex};

pub(crate) fn def() -> CopDef {
    CopDef::new("Naming/HeredocDelimiterNaming", |config| {
        let forbidden = patterns_of(config, "ForbiddenDelimiters")?;
        Ok(HeredocDelimiterNaming { forbidden })
    })
}

struct HeredocDelimiterNaming {
    forbidden: Vec<RubyRegex>,
}

impl Cop for HeredocDelimiterNaming {
    fn interests(&self) -> Interests {
        Interests::new()
    }

    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        for heredoc in heredoc::all(cx) {
            let name = delimiter(heredoc.source());
            let has_word = name.contains(|c: char| c.is_ascii_alphanumeric() || c == '_');
            if has_word && !self.forbidden.iter().any(|it| it.is_match(name)) {
                continue;
            }
            let end = heredoc.loc(Part::HeredocEnd);
            let has_text = heredoc.kind() == Kind::Str || heredoc.first_child().is_some();
            let end = end.filter(|_| has_text);
            let message = "Use meaningful heredoc delimiters.";
            cx.offense(end.unwrap_or(heredoc.span()), message);
        }
    }
}

/// `delimiter_string`
fn delimiter(opening: &str) -> &str {
    let quotes = ['\'', '"', '`'];
    let name = opening
        .trim_start_matches("<<")
        .trim_start_matches(['~', '-']);
    let name = name.strip_prefix(quotes).unwrap_or(name);
    name.split(quotes).next().unwrap_or_default()
}
