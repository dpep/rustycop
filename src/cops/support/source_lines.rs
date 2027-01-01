//! Lines as RuboCop's `processed_source` has them: without an `__END__` section, and
//! with an empty one after the final newline.

use super::util::is_space;
use crate::plugin::Cx;

/// A 1-based line, if the code has that many.
pub fn code_line<'a>(cx: &Cx<'a>, number: u32) -> Option<&'a str> {
    (1..=cx.source().code_line_count())
        .contains(&number)
        .then(|| cx.line_text(number))
}

/// `source.lines.map(&:chomp)`, for code that isn't a whole file.
pub fn lines_of(code: &str) -> impl Iterator<Item = &str> {
    let lines = code.split_terminator('\n');
    lines.map(|line| line.strip_suffix('\r').unwrap_or(line))
}

/// `blank?` of a line. Ruby's `lstrip` takes null characters along.
pub fn is_blank(line: &str) -> bool {
    line.chars().all(|c| is_space(c) || c == '\0')
}

/// `comment_line?`: it may be in a string.
pub fn looks_like_comment(line: &str) -> bool {
    line.trim_start_matches(is_space).starts_with('#')
}
