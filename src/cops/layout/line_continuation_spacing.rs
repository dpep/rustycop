//! Adapted from RuboCop's `layout/line_continuation_spacing.rb` (MIT, Copyright (c)
//! Bozhidar Batsov).

use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::parser_tokens::last_token_start;
use crate::cops::support::util::is_space;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/LineContinuationSpacing", |config| {
        let styles = [("space", true), ("no_space", false)];
        let has_space = EnforcedStyle::new(config, &styles)?.chosen();
        Ok(LineContinuationSpacing { has_space })
    })
}

struct LineContinuationSpacing {
    has_space: bool,
}

impl Cop for LineContinuationSpacing {
    fn interests(&self) -> Interests {
        Interests::new().tokens()
    }

    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        // The Ruby looks at the file as it is on disk, where a `\r` ends the line.
        let raw = cx.source().raw();
        let mut ends = memchr::memmem::find_iter(raw, b"\\\n").peekable();
        if ends.peek().is_none() && raw.last() != Some(&b'\\') {
            return;
        }
        let last_line = match last_token_start(cx.tokens(), cx) {
            Some(start) => cx.line(start),
            None => cx.source().code_line_count(),
        };
        let mut lines: Vec<u32> = if cx.source().has_crlf() {
            let newlines = raw.split(|&byte| byte == b'\n');
            let escaped = (1..)
                .zip(newlines)
                .filter(|(_, line)| line.ends_with(b"\\"));
            escaped.map(|(line, _)| line).collect()
        } else {
            ends.map(|at| cx.line(at as u32)).collect()
        };
        let text = cx.source().text();
        if text.ends_with('\\') && !cx.source().has_crlf() {
            lines.push(cx.source().line_count());
        }
        let mut ignored = None;
        for line in lines.into_iter().take_while(|line| *line <= last_line) {
            let Some(at) = self.offending_space(line, cx) else {
                continue;
            };
            let ignored = ignored.get_or_insert_with(|| ignored_places(cx));
            if ignored.iter().any(|place| place.contains(at)) {
                continue;
            }
            let (message, fixed) = match self.has_space {
                true => ("Use one space in front of backslash.", " \\"),
                false => ("Use zero spaces in front of backslash.", "\\"),
            };
            cx.offense_with_fix(at, message, |fixer, _| fixer.replace(at, fixed));
        }
    }
}

impl LineContinuationSpacing {
    /// The space before the backslash that ends a line, with the backslash.
    fn offending_space(&self, line: u32, cx: &Cx<'_>) -> Option<Span> {
        let span = cx.source().line_span(line);
        let code = cx.text(span).strip_suffix('\\')?;
        let space = code.len() - code.trim_end_matches(is_space).len();
        let is_wrong = match self.has_space {
            true => space != 1,
            false => space > 0,
        };
        is_wrong.then(|| Span::new(span.end - 1 - space as u32, span.end))
    }
}

/// Where a backslash before a newline is no line continuation, or is one in a literal.
fn ignored_places(cx: &Cx<'_>) -> Vec<Span> {
    let nodes = cx.root().into_iter().flat_map(Node::each_node);
    let literals = nodes.filter_map(|node| match node.kind() {
        Kind::Array => node.is_percent_literal().then(|| node.span()),
        Kind::Str | Kind::Dstr => {
            let in_literal = |parent: Node<'_>| parent.is_any(&[Kind::Regexp, Kind::Xstr]);
            if node.is_heredoc() {
                node.loc(Part::HeredocBody)
            } else if node.loc(Part::Begin).is_some() || node.parent().is_some_and(in_literal) {
                Some(node.span())
            } else {
                None
            }
        }
        Kind::Gvar => (node.source() == "$\\").then(|| node.span()),
        _ => None,
    });
    let comments = cx.comments().iter().map(|comment| comment.span);
    literals.chain(comments).collect()
}
