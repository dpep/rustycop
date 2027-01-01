use crate::cops::support::alignment::Alignment;
use crate::cops::support::check_assignment::assignment_of;
use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::end_keyword_alignment::{check_end, start_line_span};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/EndAlignment", |config| {
        let styles = [
            ("keyword", Style::Keyword),
            ("variable", Style::Variable),
            ("start_of_line", Style::StartOfLine),
        ];
        Ok(EndAlignment {
            alignment: Alignment::new(config),
            style: EnforcedStyle::of(config, "EnforcedStyleAlignWith", &styles)?,
        })
    })
}

#[derive(Clone, Copy, PartialEq)]
enum Style {
    Keyword,
    Variable,
    StartOfLine,
}

struct EndAlignment {
    alignment: Alignment,
    style: EnforcedStyle<Style>,
}

impl Cop for EndAlignment {
    fn interests(&self) -> Interests {
        use Kind::*;
        Interests::new().kinds(&[If, While, Until, Case, CaseMatch, Class, Sclass, Module])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let (Some(keyword), Some(_)) = (node.loc(Part::Keyword), node.loc(Part::End)) else {
            return;
        };
        let line = start_line_span(node, cx);
        let targets = match assignment(node) {
            Some(outer) => {
                let variable = if starts_later(node, outer) {
                    keyword
                } else {
                    outer.span().to(keyword)
                };
                [
                    (Style::Keyword, keyword),
                    (Style::StartOfLine, line),
                    (Style::Variable, variable),
                ]
            }
            None => [
                (Style::Keyword, keyword),
                (Style::Variable, keyword),
                (Style::StartOfLine, line),
            ],
        };
        check_end(node, &self.style, &targets, cx, |fixer, end, cx| {
            let start = self.start_to_align_with(node, line);
            self.alignment.align_end(fixer, end, cx.column(start), cx);
        });
    }
}

impl EndAlignment {
    /// `alignment_node`, which finds an assignment more often than the check does.
    fn start_to_align_with(&self, node: Node<'_>, line: Span) -> u32 {
        let base = match self.style.chosen() {
            Style::Keyword => node,
            Style::StartOfLine => return line.start,
            Style::Variable => case_argument(node)
                .filter(|outer| !starts_later(node, *outer))
                .or_else(|| leading_assignment(node).filter(|outer| !starts_later(node, *outer)))
                .unwrap_or(node),
        };
        base.span().start
    }
}

fn starts_later(node: Node<'_>, outer: Node<'_>) -> bool {
    node.first_line() > outer.first_line()
}

/// What the check takes for the assignment of a node's value.
fn assignment(node: Node<'_>) -> Option<Node<'_>> {
    match node.kind() {
        Kind::Class | Kind::Sclass | Kind::Module => node.parent().filter(|p| p.is_assignment()),
        _ => leading_assignment(node).or_else(|| case_argument(node)),
    }
}

/// The call that a `case` is an argument of, be it the last one or not.
fn case_argument(node: Node<'_>) -> Option<Node<'_>> {
    let is_case = matches!(node.kind(), Kind::Case | Kind::CaseMatch);
    node.parent().filter(|_| is_case && node.is_argument())
}

/// The assignment or call whose value starts with this node, as in `a = b && c`:
/// `assignment_or_method_call`.
fn leading_assignment(node: Node<'_>) -> Option<Node<'_>> {
    let mut value = node;
    loop {
        if let Some(outer) = assignment_of(value) {
            return Some(outer);
        }
        let parent = value.parent()?;
        let is_leading = matches!(parent.kind(), Kind::Begin | Kind::And | Kind::Or)
            && parent.first_child().is_some_and(|first| first.is(value));
        if !is_leading {
            return None;
        }
        value = parent;
    }
}
