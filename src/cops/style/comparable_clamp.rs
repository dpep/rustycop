//! Adapted from RuboCop's `style/comparable_clamp.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::alignment::Alignment;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/ComparableClamp", |config| {
        Ok(ComparableClamp {
            alignment: Alignment::new(config),
        })
    })
    .min_ruby(2, 4)
}

struct ComparableClamp {
    alignment: Alignment,
}

impl Cop for ComparableClamp {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::If]).sends(&["min", "max"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if node.kind() == Kind::Send {
            if takes_opposite_of_pair(node) {
                cx.offense(node, "Use `Comparable#clamp` instead.");
            }
            return;
        }
        if !is_clamp(node) {
            return;
        }
        let [Some(first), Some(second), Some(value)] = node.branches()[..] else {
            cx.hand_over("RuboCop fails on a clamp without `elsif`");
            return;
        };
        let (min, max) = if checks_minimum(node, value) {
            (first.source(), second.source())
        } else {
            (second.source(), first.source())
        };
        let value = if needs_parentheses(value) {
            format!("({})", value.source())
        } else {
            value.source().to_owned()
        };
        let clamp = format!("{value}.clamp({min}, {max})");
        let message = format!("Use `{clamp}` instead of `if/elsif/else`.");
        cx.offense_with_fix(node, message, |fixer, cx| {
            if node.is_elsif() {
                fixer.insert_before(node, "else\n");
                fixer.replace(node, self.alignment.indentation(node, cx) + &clamp);
            } else {
                fixer.replace(node, clamp);
            }
        });
    }
}

/// `if_elsif_else_condition?`
fn is_clamp(node: Node<'_>) -> bool {
    let Some((condition, limit, rest)) = parts(node) else {
        return false;
    };
    let Some((other_condition, other_limit, value)) = Some(rest)
        .filter(|it| it.kind() == Kind::If)
        .and_then(parts)
    else {
        return false;
    };
    is_less(condition, value, limit) && is_less(other_condition, other_limit, value)
        || is_less(condition, limit, value) && is_less(other_condition, value, other_limit)
}

/// The condition, and what it chooses between.
fn parts(node: Node<'_>) -> Option<(Node<'_>, Node<'_>, Node<'_>)> {
    Some((node.condition()?, node.place(1)?, node.place(2)?))
}

/// `a < b` or `b > a`
fn is_less(condition: Node<'_>, a: Node<'_>, b: Node<'_>) -> bool {
    let Some((left, right)) = operands(condition) else {
        return false;
    };
    condition.is_method("<") && left.same_code(a) && right.same_code(b)
        || condition.is_method(">") && left.same_code(b) && right.same_code(a)
}

fn operands(comparison: Node<'_>) -> Option<(Node<'_>, Node<'_>)> {
    let mut arguments = comparison.arguments();
    let right = arguments
        .next()
        .filter(|_| comparison.kind() == Kind::Send)?;
    arguments.next().is_none().then_some(())?;
    Some((comparison.receiver()?, right))
}

/// `min_condition?`, which compares text: a value in other words makes the first limit the
/// maximum.
fn checks_minimum(node: Node<'_>, value: Node<'_>) -> bool {
    let condition = node.condition();
    let Some((left, right)) = condition.and_then(operands) else {
        return false;
    };
    let is = |name| condition.is_some_and(|it| it.is_method(name));
    left.source() == value.source() && is("<") || right.source() == value.source() && is(">")
}

fn needs_parentheses(value: Node<'_>) -> bool {
    use Kind::*;
    value.is_any(&[And, Or, If, Irange, Erange])
        || value.is_assignment()
        || value.kind() == Send && value.is_operator_method()
}

/// `array_min_max?`: `[[a, b].max, c].min`
fn takes_opposite_of_pair(node: Node<'_>) -> bool {
    let opposite = if node.is_method("min") { "max" } else { "min" };
    let is_of_pair = |call: Node<'_>, name: &str| {
        let pair = call.receiver().filter(|it| it.kind() == Kind::Array);
        call.kind() == Kind::Send
            && call.is_method(name)
            && !call.has_arguments()
            && pair.is_some_and(|it| it.children().count() == 2)
    };
    let name = node.method_name().unwrap_or_default();
    is_of_pair(node, name)
        && node.receiver().is_some_and(|pair| {
            let mut items = pair.children();
            items.any(|it| is_of_pair(it, opposite))
        })
}
