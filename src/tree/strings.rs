//! Strings that span lines: the parser gem has one node per line.
//!
//! Follows `string_nodes_from_line_continuations` in rubocop-ast's
//! `prism_compiler.rb` (MIT, Copyright (c) Bozhidar Batsov and contributors),
//! quirks included, because cops see the ranges it makes.

use crate::source::Span;

fn lines(text: &[u8]) -> impl Iterator<Item = &[u8]> {
    text.split_inclusive(|&b| b == b'\n')
}

fn is_percent_array(opening: &[u8]) -> bool {
    [b"%w", b"%W", b"%i", b"%I"]
        .iter()
        .any(|p| opening.starts_with(*p))
}

fn trailing_backslashes(text: &[u8]) -> usize {
    text.iter().rev().take_while(|&&b| b == b'\\').count()
}

/// Whether the line's newline is escaped.
fn continues(line: &[u8]) -> bool {
    let Some(line) = line.strip_suffix(b"\n") else {
        return false;
    };
    trailing_backslashes(line.strip_suffix(b"\r").unwrap_or(line)) % 2 == 1
}

/// How many `\n` escapes the line has, not counting one that ends the string.
fn newline_escapes(line: &[u8]) -> usize {
    let escaped = |&(i, &b): &(usize, &u8)| b == b'n' && trailing_backslashes(&line[..i]) % 2 == 1;
    let count = line.iter().enumerate().filter(escaped).count();
    let last = line.ends_with(b"n") && trailing_backslashes(&line[..line.len() - 1]) % 2 == 1;
    count - usize::from(last)
}

/// The value and range of each node for a string whose `content`, as written,
/// starts at `start`.
pub(super) fn split_lines(
    unescaped: &[u8],
    content: &[u8],
    start: u32,
    opening: &[u8],
) -> Vec<(Vec<u8>, Span)> {
    let percent_array = is_percent_array(opening);
    let raw = opening.ends_with(b"'")
        || [b"%q", b"%s", b"%w", b"%i"]
            .iter()
            .any(|p| opening.starts_with(*p));
    if raw {
        raw_lines(unescaped, content, start, percent_array)
    } else {
        let regexp = opening == b"/" || opening.starts_with(b"%r");
        escaped_lines(unescaped, content, start, percent_array, regexp)
    }
}

fn raw_lines(
    unescaped: &[u8],
    content: &[u8],
    mut start: u32,
    percent_array: bool,
) -> Vec<(Vec<u8>, Span)> {
    let mut nodes = Vec::new();
    let mut values = lines(unescaped);
    let mut value = Vec::new();
    let mut length = 0;
    let mut written = lines(content).peekable();
    while let Some(line) = written.next() {
        length += line.len() as u32;
        value.extend_from_slice(values.next().unwrap_or_default());
        // Only `%w` and `%i` can continue a line.
        if percent_array && line.ends_with(b"\\\n") && written.peek().is_some() {
            continue;
        }
        nodes.push((std::mem::take(&mut value), Span::new(start, start + length)));
        start += line.len() as u32;
        length = 0;
    }
    nodes
}

fn escaped_lines(
    unescaped: &[u8],
    content: &[u8],
    mut start: u32,
    percent_array: bool,
    regexp: bool,
) -> Vec<(Vec<u8>, Span)> {
    // For each line of the value: how much source it used, and whether a node
    // ends with it. An escaped `\n` also ends a line of the value.
    let mut ends: Vec<(u32, bool)> = Vec::new();
    let mut chunk_lengths = Vec::new();
    let mut written = lines(content).peekable();
    while written.peek().is_some() {
        let (mut length, mut count, mut escapes) = (0, 0, 0);
        for line in written.by_ref() {
            length += line.len() as u32;
            count += 1;
            if !regexp {
                escapes += newline_escapes(line);
            }
            if !continues(line) {
                break;
            }
        }
        chunk_lengths.push(length);
        let extra = if percent_array { count } else { 1 };
        ends.resize(ends.len() + escapes + extra - 1, (0, false));
        ends.push((length, true));
    }

    let mut nodes = Vec::new();
    let mut value = Vec::new();
    let mut length = 0;
    let mut chunks = chunk_lengths.into_iter();
    for (i, line) in lines(unescaped).enumerate() {
        value.extend_from_slice(line);
        let &(used, ends_node) = ends.get(i).unwrap_or(&(0, false));
        length += used;
        if ends_node {
            nodes.push((std::mem::take(&mut value), Span::new(start, start + length)));
            start += chunks.next().unwrap_or(0);
            length = 0;
        }
    }
    nodes
}
