//! Adapted from RuboCop's `style/sole_nested_conditional.rb` (MIT, Copyright (c) Bozhidar
//! Batsov).

use crate::cops::support::ast_with_comments::comments_of;
use crate::cops::support::ignored_node::{ignore_node, is_ignored_node};
use crate::cops::support::range_help::{
    Side, Space, by_whole_lines_with_newline, with_surrounding_space,
};
use crate::cops::support::reparsed_equivalence::correction_parses;
use crate::cops::support::util::same_line;
use crate::plugin::{Cop, CopDef, Cx, Fixer, Interests, Kind, Node, Part, Span, Value};
use std::borrow::Cow;

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/SoleNestedConditional", |config| {
        Ok(SoleNestedConditional {
            allows_modifiers: config.get("AllowModifier").is_some_and(Value::is_truthy),
        })
    })
}

struct SoleNestedConditional {
    allows_modifiers: bool,
}

impl Cop for SoleNestedConditional {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::If])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(inner) = node.if_branch().filter(|inner| inner.kind() == Kind::If) else {
            return;
        };
        if [node, inner].iter().any(|n| n.has_else())
            || node.is_elsif()
            || self.allows_modifiers && (node.is_modifier_form() || inner.is_modifier_form())
        {
            return;
        }
        let (Some(outer), Some(inner)) = (Conditional::of(node), Conditional::of(inner)) else {
            return;
        };
        if sets_variable(outer.condition, inner.condition.source()) {
            return;
        }
        let comments = comments_before_condition(inner, cx);
        if !correction_parses(cx, node, |fixer| merge(fixer, outer, inner, &comments, cx)) {
            return;
        }
        let message = format!(
            "Consider merging nested conditions into outer `{}` conditions.",
            cx.text(outer.keyword)
        );
        cx.offense_with_fix(inner.keyword, message, |fixer, cx| {
            if is_ignored_node(cx, node) {
                return;
            }
            merge(fixer, outer, inner, &comments, cx);
            ignore_node(cx, inner.node);
        });
    }
}

#[derive(Clone, Copy)]
struct Conditional<'a> {
    node: Node<'a>,
    keyword: Span,
    condition: Node<'a>,
}

impl<'a> Conditional<'a> {
    fn of(node: Node<'a>) -> Option<Self> {
        Some(Self {
            node,
            keyword: node.loc(Part::Keyword)?,
            condition: node.condition()?,
        })
    }

    /// The condition as it can follow `if`, also for an `unless`: `chainable_condition`.
    fn code(self, cx: &Cx<'_>) -> Cow<'a, str> {
        let code = with_parentheses(self.condition, cx);
        if self.node.is_if() {
            code
        } else if self.condition.kind() == Kind::And {
            format!("!({code})").into()
        } else {
            format!("!{code}").into()
        }
    }
}

/// `if a = b` before `if a`, which would be another `a` if they were one condition.
fn sets_variable(condition: Node<'_>, name: &str) -> bool {
    use Kind::*;
    condition
        .each_node()
        .any(|node| node.is_any(&[Lvasgn, Ivasgn, Cvasgn, Gvasgn]) && node.name() == Some(name))
}

/// The comments that merging would leave between the conditions, each with a newline.
fn comments_before_condition<'a>(inner: Conditional<'a>, cx: &mut Cx<'a>) -> String {
    let mut code = String::new();
    for comment in comments_of(cx, inner.node) {
        if comment.line < inner.condition.first_line() {
            code.push_str(cx.text(comment));
            code.push('\n');
        }
    }
    code
}

fn merge<'a>(
    fixer: &mut Fixer,
    outer: Conditional<'a>,
    inner: Conditional<'a>,
    comments: &str,
    cx: &Cx<'a>,
) {
    if outer.node.is_modifier_form() {
        replace_condition(fixer, inner, cx);
        fixer.insert_before(inner.condition, format!("{} && ", outer.code(cx)));
        remove_modifier(fixer, outer, cx);
        return;
    }
    replace_condition(fixer, outer, cx);
    if inner.node.is_modifier_form() {
        fixer.insert_after(outer.condition, format!(" && {}", inner.code(cx)));
        remove_modifier(fixer, inner, cx);
        return;
    }
    let between = Span::new(outer.condition.span().end, inner.condition.span().start);
    fixer.replace(between, " && ");
    fixer.replace(inner.condition, inner.code(cx));
    if let (Some(outer_end), Some(inner_end)) =
        (outer.node.loc(Part::End), inner.node.loc(Part::End))
    {
        fixer.remove(redundant_end(outer_end, inner_end, cx));
    }
    if !comments.is_empty() {
        fixer.insert_before(outer.keyword, comments);
    }
}

/// `correct_node`
fn replace_condition(fixer: &mut Fixer, conditional: Conditional<'_>, cx: &Cx<'_>) {
    if conditional.node.is_unless() {
        fixer.replace(conditional.keyword, "if");
    }
    fixer.replace(conditional.condition, conditional.code(cx));
}

fn remove_modifier(fixer: &mut Fixer, modifier: Conditional<'_>, cx: &Cx<'_>) {
    let modifier = modifier.keyword.to(modifier.condition.span());
    let space = Space {
        newlines: false,
        ..Space::default()
    };
    fixer.remove(with_surrounding_space(cx, modifier, space));
}

/// One `end` of the two, with its line if it is alone there.
fn redundant_end(outer: Span, inner: Span, cx: &Cx<'_>) -> Span {
    if same_line(cx, outer, inner) {
        return Span::new(inner.start, outer.start);
    }
    for end in [outer, inner] {
        let line = by_whole_lines_with_newline(cx, end);
        if cx.text(line).trim() == "end" {
            return line;
        }
    }
    let right = Space {
        side: Side::Right,
        newlines: false,
        ..Space::default()
    };
    with_surrounding_space(cx, inner, right)
}

// --- conditions as operands of `&&` ---

/// `add_parentheses_if_needed`
fn with_parentheses<'a>(condition: Node<'a>, cx: &Cx<'_>) -> Cow<'a, str> {
    if !needs_parentheses(condition.send_node().unwrap_or(condition)) {
        return condition.source().into();
    }
    let has_bare_arguments =
        condition.kind().is_call() && condition.has_arguments() && !condition.is_operator_method();
    if has_bare_arguments
        && let (Some(selector), Some(first)) = (condition.selector(), condition.first_argument())
    {
        let span = condition.span();
        let call = cx.text(Span::new(span.start, selector.end));
        let arguments = cx.text(Span::new(first.span().start, span.end));
        format!("{call}({arguments})").into()
    } else if condition.kind() == Kind::And {
        with_parentheses_around_assignments(condition, cx)
    } else {
        format!("({})", condition.source()).into()
    }
}

/// `add_parentheses?`
fn needs_parentheses(node: Node<'_>) -> bool {
    node.is_assignment()
        || node.kind() == Kind::Or
        || node.kind() == Kind::And && node.descendants().any(Node::is_assignment)
        || node.kind().is_call()
            && (node.has_arguments() && !node.is_parenthesized() || node.is_prefix_not())
}

/// `parenthesized_and`: of the last operands, not of the first.
fn with_parentheses_around_assignments<'a>(and: Node<'a>, cx: &Cx<'_>) -> Cow<'a, str> {
    let (Some(lhs), Some(rhs), Some(operator)) = (and.lhs(), and.rhs(), and.loc(Part::Operator))
    else {
        return and.source().into();
    };
    let space = Space {
        whitespace: true,
        ..Space::default()
    };
    let operator = cx.text(with_surrounding_space(cx, operator, space));
    let rhs = if rhs.kind() == Kind::And {
        with_parentheses_around_assignments(rhs, cx)
    } else if rhs.is_assignment() {
        format!("({})", rhs.source()).into()
    } else {
        rhs.source().into()
    };
    format!("{}{operator}{rhs}", lhs.source()).into()
}
