use crate::cops::support::range_help::{Space, with_surrounding_space};
use crate::cops::support::util::is_space;
use crate::plugin::{Cop, CopDef, Cx, Interests, Node, NodeId, Part, Span, Value};

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/TrailingWhitespace", |config| {
        let allows = config.get("AllowInHeredoc");
        Ok(TrailingWhitespace {
            allows_in_heredoc: allows.is_some_and(Value::is_truthy),
        })
    })
}

struct TrailingWhitespace {
    allows_in_heredoc: bool,
}

impl Cop for TrailingWhitespace {
    fn interests(&self) -> Interests {
        Interests::new()
    }

    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        let source = cx.source();
        let text = source.text();
        let mut heredocs = None;
        let ends = source.line_starts()[1..].iter().map(|next| next - 1);
        let ends = ends.chain([text.len() as u32]);
        for (line, end) in (1..=source.code_line_count()).zip(ends) {
            // A space that isn't ASCII ends in one of these bytes too.
            let last = text.as_bytes()[..end as usize].last();
            if !last.is_some_and(|&byte| matches!(byte, b' ' | b'\t' | 0x80..)) {
                continue;
            }
            let at = source.line_span(line);
            let code = cx.text(at).trim_end_matches(is_horizontal_space);
            let space = Span::new(at.start + code.len() as u32, at.end);
            if space.is_empty() {
                continue;
            }
            let heredocs = heredocs.get_or_insert_with(|| heredoc_lines(cx));
            let heredoc = heredocs.iter().find(|heredoc| heredoc.has(line));
            let heredoc = heredoc.map(|heredoc| cx.node(heredoc.node));
            if heredoc.is_some() && self.allows_in_heredoc {
                continue;
            }
            let message = "Trailing whitespace detected.";
            cx.offense_with_fix(space, message, |fixer, cx| {
                let Some(heredoc) = heredoc else {
                    fixer.remove(space);
                    return;
                };
                let size = space.len();
                let level = indent_level(heredoc, cx);
                let is_whole_line = is_whole_line(space, cx);
                if is_whole_line && size <= level {
                    fixer.remove(space);
                } else if !heredoc.source().ends_with('\'') {
                    let indent = if is_whole_line { level } else { 0 };
                    fixer.wrap(Span::new(space.start + indent, space.end), "#{'", "'}");
                }
            });
        }
    }
}

/// `[[:blank:]]`
fn is_horizontal_space(c: char) -> bool {
    c == '\t' || c.is_whitespace() && !is_space_that_breaks(c)
}

/// Whitespace that isn't a space separator.
fn is_space_that_breaks(c: char) -> bool {
    c != ' ' && is_space(c) || matches!(c, '\u{85}' | '\u{2028}' | '\u{2029}')
}

struct HeredocLines {
    node: NodeId,
    first: u32,
    /// The line with its closing delimiter.
    end: u32,
}

impl HeredocLines {
    fn has(&self, line: u32) -> bool {
        (self.first..self.end).contains(&line)
    }
}

/// An outer one comes before those inside it.
fn heredoc_lines(cx: &Cx<'_>) -> Vec<HeredocLines> {
    let Some(root) = cx.root() else {
        return Vec::new();
    };
    let heredocs = root.each_node().filter(|node| node.is_heredoc());
    let lines = heredocs.filter_map(|node| {
        let body = node.loc(Part::HeredocBody)?;
        Some(HeredocLines {
            node: node.id(),
            first: cx.line(body.start),
            end: cx.line(body.end),
        })
    });
    lines.collect()
}

/// How far the heredoc's text is indented, where it isn't blank. In ASCII spaces, which
/// each of its lines then starts with.
fn indent_level(heredoc: Node<'_>, cx: &Cx<'_>) -> u32 {
    let body = heredoc.loc(Part::HeredocBody).map_or("", |at| cx.text(at));
    let lines = body.split_inclusive('\n');
    let indents = lines.filter_map(|line| {
        let code = line.trim_start_matches(is_space);
        let indent = &line[..line.len() - code.len()];
        (!indent.ends_with('\n')).then_some(indent.len() as u32)
    });
    indents.min().unwrap_or(0)
}

/// `whitespace_only?`
fn is_whole_line(space: Span, cx: &Cx<'_>) -> bool {
    let around = with_surrounding_space(cx, space, Space::default());
    let text = cx.text(around);
    text.starts_with('\n') && text.ends_with('\n')
}
