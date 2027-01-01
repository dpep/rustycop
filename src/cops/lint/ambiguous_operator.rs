//! Adapted from RuboCop's `lint/ambiguous_operator.rb` (MIT, Copyright (c) Bozhidar
//! Batsov).

use crate::cops::support::util::add_parentheses;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/AmbiguousOperator", |_| Ok(AmbiguousOperator))
}

struct AmbiguousOperator;

impl Cop for AmbiguousOperator {
    fn interests(&self) -> Interests {
        Interests::new()
    }

    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        for warning in cx.warnings() {
            let (operator, actual, possible) = match warning.kind.as_str() {
                "ambiguous_first_argument_plus" => ("+", "positive number", "an addition"),
                "ambiguous_first_argument_minus" => ("-", "negative number", "a subtraction"),
                "ambiguous_prefix_star" => ("*", "splat", "a multiplication"),
                "ambiguous_prefix_ampersand" => ("&", "block", "a binary AND"),
                "ambiguous_prefix_star_star" => ("**", "keyword splat", "an exponent"),
                _ => continue,
            };
            let Some(call) = call_with_operand(warning.span.start, operator, cx) else {
                continue;
            };
            let message = format!(
                "Ambiguous {actual} operator. Parenthesize the method arguments if it's surely \
                 a {actual} operator, or add a whitespace to the right of the `{operator}` if it \
                 should be {possible}."
            );
            cx.offense_with_fix(warning.span, message, |fixer, cx| {
                add_parentheses(fixer, call, cx);
            });
        }
    }
}

/// What is given the argument that starts with the operator.
fn call_with_operand<'a>(start: u32, operator: &str, cx: &Cx<'a>) -> Option<Node<'a>> {
    let root = cx.root()?;
    let mut nodes = root.each_node().filter(|node| node.span().start == start);
    let splat = nodes.find_map(|node| match node.kind() {
        Kind::Splat | Kind::BlockPass => node.parent(),
        Kind::Kwsplat => node.parent()?.parent(),
        _ => None,
    });
    splat.or_else(|| {
        let mut calls = root.each_node().filter(|node| node.kind() == Kind::Send);
        calls.find(|call| {
            call.first_argument()
                .is_some_and(|arg| arg.span().start == start && arg.source().starts_with(operator))
        })
    })
}
