//! Lines found by looking for the nearest line breaks, which is cheaper than asking
//! for their numbers.

use super::util::is_space;
use crate::plugin::{Cx, Span};

/// Where the line after this offset's starts.
pub fn next_line(cx: &Cx<'_>, offset: u32) -> Option<u32> {
    let rest = &cx.source().text().as_bytes()[offset as usize..];
    let newline = memchr::memchr(b'\n', rest)?;
    Some(offset + newline as u32 + 1)
}

/// Where this offset's line starts.
pub fn line_start(cx: &Cx<'_>, offset: u32) -> u32 {
    let before = &cx.source().text().as_bytes()[..offset as usize];
    let newline = before.iter().rposition(|&byte| byte == b'\n');
    newline.map_or(0, |at| at as u32 + 1)
}

/// The lines without anything but whitespace, from the first to the last newline.
pub fn blank_lines<'a>(cx: &Cx<'a>) -> impl Iterator<Item = Span> + use<'a> {
    let text = cx.source().text().as_bytes();
    let is_space = |byte: u8| is_space(byte.into());
    let lines = cx.source().line_starts().windows(2);
    lines.filter_map(move |starts| {
        let line = Span::new(starts[0], starts[1] - 1);
        let text = &text[line.start as usize..line.end as usize];
        // Code seldom ends in a space.
        let is_blank = text.last().is_none_or(|&last| is_space(last))
            && text.iter().all(|&byte| is_space(byte));
        is_blank.then_some(line)
    })
}

/// Whether the line that starts here has nothing on it, not even spaces.
pub fn is_empty_line(cx: &Cx<'_>, start: u32) -> bool {
    let text = cx.source().text().as_bytes();
    text.get(start as usize).is_none_or(|&byte| byte == b'\n')
}

/// RuboCop's `source_range` with a length of one: the character at an offset, or an
/// empty place past the end of the file.
pub fn character_at(cx: &Cx<'_>, offset: u32) -> Span {
    let rest = &cx.source().text()[offset as usize..];
    let size = rest.chars().next().map_or(1, char::len_utf8);
    Span::new(offset, offset + size as u32)
}

/// How many characters of whitespace a 1-based line starts with: `line_indentation`, and
/// `line =~ /\S/` for a line with code.
pub fn line_indentation(cx: &Cx<'_>, line: u32) -> i64 {
    let text = cx.line_text(line);
    (text.len() - text.trim_start_matches(is_space).len()) as i64
}
