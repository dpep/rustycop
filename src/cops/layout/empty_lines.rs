use crate::cops::support::lines::blank_lines;
use crate::plugin::{Cop, CopDef, Cx, Interests, Span, TokenKind};

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/EmptyLines", |_config| Ok(EmptyLines))
}

struct EmptyLines;

impl Cop for EmptyLines {
    fn interests(&self) -> Interests {
        Interests::new().tokens()
    }

    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        let mut empty = blank_lines(cx)
            .filter(|line| line.is_empty())
            .map(|line| line.start)
            .peekable();
        while let Some(start) = empty.next() {
            let mut end = start + 1;
            while empty.next_if_eq(&end).is_some() {
                end += 1;
            }
            if end - start < 2 {
                continue;
            }
            for line in first_extra_line(start, end, cx)..end {
                let at = Span::new(line, line + 1);
                cx.offense_with_fix(at, "Extra blank line detected.", |fixer, _| {
                    fixer.remove(at);
                });
            }
        }
    }
}

/// Of some empty lines, the first that is one too many, or the end. Only lines between
/// tokens count.
fn first_extra_line(start: u32, end: u32, cx: &Cx<'_>) -> u32 {
    let tokens = cx.tokens();
    let next = tokens.partition_point(|token| token.span.start < end);
    let Some(after) = tokens.get(next) else {
        return end;
    };
    match tokens[..next].last() {
        // Each line of a string's text counts as a token.
        Some(last) if last.kind == TokenKind::StringContent && last.span.end >= end => end,
        // A statement can end on an empty line, if a backslash is before that.
        Some(last) if last.span.start >= start => {
            let lines = cx.line(after.span.start) - cx.line(last.span.start);
            if lines > 2 { last.span.start + 1 } else { end }
        }
        Some(_) => start + 1,
        // RuboCop looks for three newlines before it counts lines from the first.
        None if cx.line(after.span.start) > 3 && cx.source().text().contains("\n\n\n") => start + 1,
        None => end,
    }
}
