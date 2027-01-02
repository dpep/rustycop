//! Adapted from RuboCop's `layout/line_continuation_leading_space.rb` (MIT, Copyright (c)
//! Bozhidar Batsov).

use crate::cops::support::directive_comment::is_disabled_in;
use crate::cops::support::range_help::offset_beyond;
use crate::cops::support::util::is_space;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Span, Value};

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/LineContinuationLeadingSpace", |config| {
        let style = config.get("EnforcedStyle").and_then(Value::as_str);
        Ok(LineContinuationLeadingSpace {
            leading: style == Some("leading"),
        })
    })
}

struct LineContinuationLeadingSpace {
    leading: bool,
}

impl Cop for LineContinuationLeadingSpace {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Dstr]).multiline()
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if !node.source().contains('\\') {
            return;
        }
        let source = cx.source();
        let first = node.first_line();
        // RuboCop takes lines from the file on disk, and looks for them in text without `\r\n`.
        let raw = source.has_crlf().then(|| {
            let lines = source.raw().split_inclusive(|&byte| byte == b'\n');
            let lines = lines.skip(first as usize - 1).map(String::from_utf8_lossy);
            lines.take(node.line_count() as usize).collect::<Vec<_>>()
        });
        let mut returns = 0;
        let mut parts = node.children().peekable();
        for line in first..node.last_line() {
            let with_newline = |line: u32| match &raw {
                Some(lines) => lines[(line - first) as usize].as_ref(),
                None => cx.text(line_with_newline(cx, line)),
            };
            let (one, two) = (with_newline(line), with_newline(line + 1));
            returns += i64::from(one.ends_with("\r\n"));
            while parts.next_if(|part| part.last_line() <= line).is_some() {}
            let is_inside = parts.peek().is_some_and(|part| part.first_line() <= line);
            if !one.ends_with("\\\n") || is_inside {
                continue;
            }
            let (ending, beginning) = (Ending::of(one), Beginning::of(two));
            let spaces = match self.leading {
                true => ending.as_ref().map_or("", |ending| ending.spaces),
                false => beginning.as_ref().map_or("", |beginning| beginning.spaces),
            };
            if spaces.is_empty() {
                continue;
            }
            let next = line_with_newline(cx, line + 1).start;
            let before_quote = ending.as_ref().map(|ending| next - ending.size);
            let after_quote = beginning.as_ref().map(|beginning| next + beginning.size);
            let length = spaces.len() as u32;
            let (at, to) = match self.leading {
                true => (before_quote.map(|end| end - length), after_quote),
                false => (after_quote, before_quote),
            };
            let Some(at) = at else {
                continue;
            };
            let place = |offset: u32| match returns {
                0 => offset,
                returns => offset_beyond(cx, offset, returns),
            };
            let at = Span::new(place(at), place(at + length));
            let message = match self.leading {
                true => "Move trailing spaces to the start of the next line.",
                false => "Move leading spaces to the end of the previous line.",
            };
            let Some(to) = to.map(|to| Span::new(place(to), place(to))) else {
                // The Ruby raises without the other quote, but not where it doesn't correct.
                if !is_disabled_in(at, "Layout/LineContinuationLeadingSpace", cx) {
                    return;
                }
                cx.offense(at, message);
                continue;
            };
            let spaces = spaces.to_owned();
            cx.offense_with_fix(at, message, |fixer, _| {
                fixer.remove(at);
                fixer.replace(to, spaces);
            });
        }
    }
}

fn line_with_newline(cx: &Cx<'_>, line: u32) -> Span {
    let at = cx.source().line_span(line);
    Span::new(at.start, (at.end + 1).min(cx.source().text().len() as u32))
}

/// The end of a line such as `'a  ' \`.
struct Ending<'t> {
    /// Those before the quote.
    spaces: &'t str,
    /// From the quote on.
    size: u32,
}

impl<'t> Ending<'t> {
    fn of(line: &'t str) -> Option<Self> {
        let code = line.strip_suffix("\\\n")?.trim_end_matches(is_space);
        let text = code.strip_suffix(['\'', '"'])?;
        Some(Self {
            spaces: &text[text.trim_end_matches(is_space).len()..],
            size: (line.len() - text.len()) as u32,
        })
    }
}

/// The start of a line such as `  '  a'`.
struct Beginning<'t> {
    /// Up to the quote.
    size: u32,
    /// Those after it.
    spaces: &'t str,
}

impl<'t> Beginning<'t> {
    fn of(line: &'t str) -> Option<Self> {
        let text = line
            .trim_start_matches(is_space)
            .strip_prefix(['\'', '"'])?;
        let spaces = text.len() - text.trim_start_matches(is_space).len();
        Some(Self {
            size: (line.len() - text.len()) as u32,
            spaces: &text[..spaces],
        })
    }
}
