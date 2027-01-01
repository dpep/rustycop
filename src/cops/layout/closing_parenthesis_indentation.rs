use crate::cops::support::alignment::Alignment;
use crate::cops::support::lines::line_indentation;
use crate::cops::support::util::begins_its_line;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/ClosingParenthesisIndentation", |config| {
        Ok(ClosingParenthesisIndentation {
            alignment: Alignment::new(config),
        })
    })
}

struct ClosingParenthesisIndentation {
    alignment: Alignment,
}

impl Cop for ClosingParenthesisIndentation {
    fn interests(&self) -> Interests {
        Interests::new()
            .multiline()
            .every_call()
            .kinds(&[Kind::Begin, Kind::Def, Kind::Defs])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let in_parentheses = match node.kind() {
            Kind::Def | Kind::Defs => node.args(),
            _ => Some(node),
        };
        let Some(node) = in_parentheses else {
            return;
        };
        let Some(right) = node.loc(Part::End).filter(|&end| begins_its_line(cx, end)) else {
            return;
        };
        let Some(left) = node.loc(Part::Begin) else {
            return;
        };
        let elements = if node.kind().is_call() {
            node.arguments()
        } else {
            node.children()
        };
        let column = i64::from(cx.column(right.start));
        let expected = match elements.clone().next() {
            Some(first) => self.expected_column(left, first, elements, cx),
            None => {
                let candidates = [
                    line_indentation(cx, cx.line(left.start)),
                    cx.column(left.start).into(),
                    cx.column(node.span().start).into(),
                ];
                if candidates.contains(&column) {
                    return;
                }
                candidates[0]
            }
        };
        if expected == column {
            return;
        }
        let message = if expected == i64::from(cx.column(left.start)) {
            "Align `)` with `(`.".to_owned()
        } else {
            format!("Indent `)` to column {expected} (not {column})")
        };
        cx.offense_with_fix(right, message, |fixer, cx| {
            self.alignment
                .shift_span(fixer, right, expected - column, cx);
        });
    }
}

impl ClosingParenthesisIndentation {
    fn expected_column<'a>(
        &self,
        left: Span,
        first: Node<'a>,
        elements: impl Iterator<Item = Node<'a>>,
        cx: &Cx<'a>,
    ) -> i64 {
        let line = first.first_line();
        if line > cx.line(left.start) {
            return (line_indentation(cx, line) - self.alignment.width).max(0);
        }
        let column = |node: Node<'a>| cx.column(node.span().start);
        let are_aligned = if first.kind() == Kind::Hash {
            all_same(first.children().map(column))
        } else {
            all_same(elements.map(column))
        };
        if are_aligned {
            cx.column(left.start).into()
        } else {
            line_indentation(cx, line)
        }
    }
}

/// At least one, and no two different ones.
fn all_same(mut columns: impl Iterator<Item = u32>) -> bool {
    columns
        .next()
        .is_some_and(|first| columns.all(|column| column == first))
}
