//! Adapted from RuboCop's `style/negated_if_else_condition.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::directive_comment::is_disabled_in;
use crate::cops::support::range_help::{
    Side, Space, by_whole_lines_with_newline, with_surrounding_space,
};
use crate::cops::support::util::{is_space, swap};
use crate::plugin::{Cop, CopDef, Cx, Fixer, Interests, Kind, Node, NodeId, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/NegatedIfElseCondition", |_| {
        Ok(NegatedIfElseCondition)
    })
}

struct NegatedIfElseCondition;

#[derive(Default)]
struct Corrected(Vec<NodeId>);

impl Cop for NegatedIfElseCondition {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::If])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(other) = node.else_branch().filter(|it| !it.is_elsif()) else {
            return;
        };
        if node.is_elsif() {
            return;
        }
        let Some(condition) = node.condition().and_then(without_parentheses) else {
            return;
        };
        if !is_negated(condition) {
            return;
        }
        let message = if node.is_ternary() {
            "Invert the negated condition and swap the ternary branches."
        } else {
            "Invert the negated condition and swap the if-else branches."
        };
        let Some(inverted) = inverted(condition) else {
            if is_disabled_in(node, "Style/NegatedIfElseCondition", cx) {
                cx.offense(node, message);
            } else {
                cx.hand_over("RuboCop fails on a comparison without an argument");
            }
            return;
        };
        cx.offense_with_fix(node, message, |fixer, cx| {
            let corrected = &cx.state::<Corrected>().0;
            if node.ancestors().any(|it| corrected.contains(&it.id())) {
                return;
            }
            cx.state::<Corrected>().0.push(node.id());
            fixer.replace(condition, inverted);
            swap_branches(fixer, node, other, cx);
        });
    }
}

fn without_parentheses(mut node: Node<'_>) -> Option<Node<'_>> {
    while node.is_any(&[Kind::Begin, Kind::Kwbegin]) {
        node = node.first_child()?;
    }
    Some(node)
}

/// Not a double negation, nor a call with several arguments.
fn is_negated(condition: Node<'_>) -> bool {
    if condition.kind() != Kind::Send || condition.arguments().count() > 1 {
        return false;
    }
    let Some(receiver) = condition.receiver() else {
        return false;
    };
    let is_plain_not =
        |it: Node<'_>| it.kind() == Kind::Send && it.is_method("!") && !it.has_arguments();
    match condition.method_name() {
        Some("!") => !(is_plain_not(condition) && is_plain_not(receiver)),
        name => matches!(name, Some("!=" | "!~")),
    }
}

fn inverted(condition: Node<'_>) -> Option<String> {
    let source = condition.receiver()?.source();
    let operator = match condition.method_name()? {
        "!" => return Some(source.to_owned()),
        "!=" => "==",
        _ => "=~",
    };
    let argument = condition.arguments().next()?;
    Some(format!("{source} {operator} {}", argument.source()))
}

fn swap_branches(fixer: &mut Fixer, node: Node<'_>, other: Node<'_>, cx: &Cx<'_>) {
    if node.is_ternary() {
        if let Some(branch) = node.if_branch() {
            swap(fixer, branch.span(), other.span(), cx);
        }
        return;
    }
    let (Some(keyword), Some(end)) = (node.loc(Part::Else), node.loc(Part::End)) else {
        return;
    };
    if node.if_branch().is_none() {
        fixer.remove(around_else(keyword, cx));
        return;
    }
    let start = node
        .loc(Part::Begin)
        .or(node.condition().map(Node::span))
        .unwrap_or(node.span());
    let first = Span::new(start.end, keyword.start);
    swap(fixer, first, Span::new(keyword.end, end.start), cx);
}

/// `else_removal_range`
fn around_else(keyword: Span, cx: &Cx<'_>) -> Span {
    let line = cx.source().line_span(cx.line(keyword.start));
    if cx.text(line).trim_matches(is_space) == "else" {
        return by_whole_lines_with_newline(cx, keyword);
    }
    let after = cx.text(Span::new(keyword.end, line.end));
    let side = if after.trim_matches(is_space).is_empty() {
        Side::Both
    } else {
        Side::Right
    };
    let space = Space {
        side,
        newlines: false,
        ..Space::default()
    };
    with_surrounding_space(cx, keyword, space)
}
