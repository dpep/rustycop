//! Adapted from RuboCop's `style/single_line_do_end_block.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::check_single_line_suitability::SingleLineSuitability;
use crate::cops::support::heredoc;
use crate::cops::support::util::is_space;
use crate::plugin::{Cop, CopDef, Cx, Fixer, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/SingleLineDoEndBlock", |config| {
        let line_break = "Layout/RedundantLineBreak";
        let joins_lines =
            config.is_enabled(line_break) && config.for_cop(line_break).is_on("InspectBlocks");
        let joined = joins_lines.then(|| SingleLineSuitability::new(config));
        Ok(SingleLineDoEndBlock {
            joined: joined.transpose()?,
        })
    })
}

struct SingleLineDoEndBlock {
    /// What `Layout/RedundantLineBreak` would put back on one line.
    joined: Option<SingleLineSuitability>,
}

impl Cop for SingleLineDoEndBlock {
    fn interests(&self) -> Interests {
        Interests::new().kinds(Kind::ANY_BLOCK)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if node.has_braces() || node.is_multiline() {
            return;
        }
        let (Some(begin), Some(end)) = (node.loc(Part::Begin), node.loc(Part::End)) else {
            return;
        };
        let joined = self.joined.as_ref();
        if joined.is_some_and(|joined| joined.is_suitable(node, cx)) {
            return;
        }
        let message = "Prefer multiline `do`...`end` block.";
        cx.offense_with_fix(node, message, |fixer, cx| {
            let first_line = parameters(node).unwrap_or(begin);
            match heredoc_before(node, begin, cx) {
                Some(_) if has_code_after(end, cx) => {}
                Some(heredoc) => {
                    fixer.remove(Span::new(first_line.end, end.end));
                    if let Some(body) = node.body() {
                        fixer.insert_after(heredoc, format!("\n{}", body.source()));
                    }
                    let last = last_heredoc(node.body()).unwrap_or(heredoc);
                    fixer.insert_after(last, "\nend");
                }
                None => break_body(fixer, node, first_line, end),
            }
        });
    }
}

fn break_body(fixer: &mut Fixer, node: Node<'_>, first_line: Span, end: Span) {
    fixer.insert_after(first_line, "\n");
    if let Some(heredoc) = last_heredoc(node.body()) {
        fixer.remove(end);
        fixer.insert_after(heredoc, "\nend");
    } else {
        fixer.insert_before(end, "\n");
    }
}

/// Those after the `do`. A lambda's are before it.
fn parameters(node: Node<'_>) -> Option<Span> {
    let args = node.args()?;
    let is_lambda = node.send_node().is_some_and(Node::is_lambda_literal);
    (!is_lambda && args.first_child().is_some()).then(|| args.span())
}

fn has_code_after(end: Span, cx: &Cx<'_>) -> bool {
    let line = cx.source().line_span(cx.line(end.start));
    let rest = cx.text(Span::new(end.end, line.end));
    let rest = rest.trim_matches(is_space);
    !rest.is_empty() && !rest.starts_with('#')
}

/// The end of the last heredoc that opens before the `do`, on its line.
fn heredoc_before(node: Node<'_>, begin: Span, cx: &Cx<'_>) -> Option<Span> {
    let line = node.first_line();
    let before = heredoc::all(cx)
        .filter(|it| it.span().end <= begin.start && it.first_line() == line)
        .filter_map(|it| it.loc(Part::HeredocEnd));
    before.max_by_key(|end| end.start)
}

fn last_heredoc(body: Option<Node<'_>>) -> Option<Span> {
    heredoc::ends_of(body?).max_by_key(|end| end.start)
}
