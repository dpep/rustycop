use crate::cops::support::alignment::Alignment;
use crate::cops::support::check_assignment::extract_rhs;
use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::multiline_expression_indentation::{
    argument_in_method_call, correct_indentation, indentation, is_in_parentheses,
    keyword_with_special_indentation, operation_description, part_of_assignment_rhs,
    refuse_width_if_aligned,
};
use crate::cops::support::util::begins_its_line;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span};

const NAME: &str = "Layout/MultilineOperationIndentation";

/// Those that take an argument. `a[b]` is not one of them.
const OPERATORS: [&str; 22] = [
    "|", "^", "&", "<=>", "==", "===", "=~", ">", ">=", "<", "<=", "<<", ">>", "+", "-", "*", "/",
    "%", "**", "!=", "!~", "[]=",
];

pub(crate) fn def() -> CopDef {
    CopDef::new(NAME, |config| {
        refuse_width_if_aligned(NAME, config)?;
        let styles = [("aligned", true), ("indented", false)];
        Ok(MultilineOperationIndentation {
            alignment: Alignment::new(config),
            aligned: EnforcedStyle::new(config, &styles)?,
        })
    })
}

struct MultilineOperationIndentation {
    alignment: Alignment,
    aligned: EnforcedStyle<bool>,
}

impl Cop for MultilineOperationIndentation {
    fn interests(&self) -> Interests {
        Interests::new()
            .sends(&OPERATORS)
            .kinds(&[Kind::And, Kind::Or])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let (lhs, rhs) = if node.kind() == Kind::Send {
            if node.loc(Part::Dot).is_some() || node.is_unary_operation() {
                return;
            }
            (node.receiver(), node.first_argument())
        } else {
            (node.lhs(), node.rhs())
        };
        if let (Some(lhs), Some(rhs)) = (lhs, rhs) {
            self.check(node, lhs, rhs.span(), cx);
        }
    }
}

impl MultilineOperationIndentation {
    fn check<'a>(&self, node: Node<'a>, lhs: Node<'a>, rhs: Span, cx: &mut Cx<'a>) {
        if !begins_its_line(cx, rhs) || is_in_parentheses(node) {
            return self.aligned.correct_style_detected(cx);
        }
        let aligned = self.aligned.chosen();
        let by = self.delta(node, lhs, rhs, aligned, cx);
        if by == 0 {
            return self.aligned.correct_style_detected(cx);
        }
        let what = operation_description(node, rhs);
        let message = if should_align(node, rhs, aligned, cx) {
            format!("Align the operands of {what} spanning multiple lines.")
        } else {
            let expected = correct_indentation(node, self.alignment);
            let used = i64::from(cx.column(rhs.start)) - indentation(lhs, cx);
            format!(
                "Use {expected} (not {used}) spaces for indenting {what} spanning multiple lines."
            )
        };
        cx.offense_with_fix(rhs, message, |fixer, cx| {
            self.alignment.shift_span(fixer, rhs, by, cx);
            if self.delta(node, lhs, rhs, !aligned, cx) == 0 {
                self.aligned.opposite_style_detected(cx);
            } else {
                cx.no_acceptable_style();
            }
        });
    }

    /// How far the right side is from where a style wants it.
    fn delta(&self, node: Node<'_>, lhs: Node<'_>, rhs: Span, aligned: bool, cx: &Cx<'_>) -> i64 {
        let column = if should_align(node, rhs, aligned, cx) {
            cx.column(node.span().start).into()
        } else {
            indentation(lhs, cx) + correct_indentation(node, self.alignment)
        };
        column - i64::from(cx.column(rhs.start))
    }
}

fn should_align(node: Node<'_>, rhs: Span, aligned: bool, cx: &Cx<'_>) -> bool {
    let assignment = part_of_assignment_rhs(node, rhs);
    let value = assignment.and_then(extract_rhs);
    if value.is_some_and(|value| begins_its_line(cx, value)) {
        return true;
    }
    aligned
        && (assignment.is_some()
            || keyword_with_special_indentation(node).is_some()
            || argument_in_method_call(node, false)
                .is_some_and(|call| call.def_modifier().is_none()))
}
