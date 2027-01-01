//! Adapted from RuboCop's `style/redundant_heredoc_delimiter_quotes.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::heredoc;
use crate::plugin::{Cop, CopDef, Cx, Interests, Node, Part, RubyRegex};
use std::sync::LazyLock;

static NON_WORD: LazyLock<RubyRegex> =
    LazyLock::new(|| RubyRegex::new(r"\W").expect("the pattern is fixed"));

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/RedundantHeredocDelimiterQuotes", |_config| {
        Ok(RedundantHeredocDelimiterQuotes)
    })
}

struct RedundantHeredocDelimiterQuotes;

impl Cop for RedundantHeredocDelimiterQuotes {
    fn interests(&self) -> Interests {
        Interests::new()
    }

    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        for heredoc in heredoc::all(cx) {
            let Some(replacement) = without_quotes(heredoc, cx) else {
                continue;
            };
            let message = format!(
                "Remove the redundant heredoc delimiter quotes, use `{replacement}` instead."
            );
            cx.offense_with_fix(heredoc, message, |fixer, _| {
                fixer.replace(heredoc, replacement);
            });
        }
    }
}

/// `<<~A` for `<<~'A'`, if that is the same.
fn without_quotes(heredoc: Node<'_>, cx: &Cx<'_>) -> Option<String> {
    let source = heredoc.source();
    let delimiter = source.trim_start_matches(['<', '~', '-']);
    let kind = &source[..source.len() - delimiter.len()];
    let quote = delimiter
        .chars()
        .next()
        .filter(|c| matches!(c, '"' | '\''))?;
    if NON_WORD.is_match(cx.text(heredoc.loc(Part::HeredocEnd)?).trim()) {
        return None;
    }
    let body = cx.text(heredoc.loc(Part::HeredocBody)?);
    let has_special = || ["#{", "#@", "#$", "\\"].iter().any(|it| body.contains(it));
    if quote == '\'' && has_special() {
        return None;
    }
    let name = delimiter.trim_matches(quote);
    (!name.is_empty()).then(|| format!("{kind}{name}"))
}
