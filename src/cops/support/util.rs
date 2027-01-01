//! RuboCop's `Util`, and what Ruby's regexps mean by their letters.

use crate::plugin::{Cx, Span};

/// What `\s` matches. Rust's `is_ascii_whitespace` leaves out the vertical tab.
pub fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\t'..='\r')
}

/// Nothing but whitespace precedes it on its line: `begins_its_line?`.
pub fn begins_its_line(cx: &Cx<'_>, at: impl Into<Span>) -> bool {
    let start = at.into().start;
    let line = cx.source().line_span(cx.line(start));
    let before = cx.text(Span::new(line.start, start));
    before.chars().all(is_space) && !cx.source().text()[start as usize..].starts_with(is_space)
}
