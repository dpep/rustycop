//! Adapted from RuboCop's `style/double_negation.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/DoubleNegation", |config| {
        let styles = [("allowed_in_returns", true), ("forbidden", false)];
        let allows_returns = EnforcedStyle::new(config, &styles)?;
        Ok(DoubleNegation { allows_returns })
    })
}

struct DoubleNegation {
    allows_returns: EnforcedStyle<bool>,
}

impl Cop for DoubleNegation {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["!"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(inner) = node
            .receiver()
            .filter(|it| is_negation(*it) && node.is_prefix_bang())
        else {
            return;
        };
        let is_longer = inner.receiver().is_some_and(is_negation)
            || node.parent().is_some_and(|parent| {
                is_negation(parent) && parent.receiver().is_some_and(|it| it.is(node))
            });
        if is_longer || node.has_arguments() || inner.has_arguments() {
            return;
        }
        if self.allows_returns.chosen() {
            match is_returned(node) {
                Some(false) => {}
                Some(true) => return,
                None => {
                    cx.hand_over("RuboCop fails on `!!` in the parameters of such a method");
                    return;
                }
            }
        }
        if let Some(selector) = node.selector() {
            let message = "Avoid the use of double negation (`!!`).";
            cx.offense_with_fix(selector, message, |fixer, _| {
                fixer.remove(selector);
                fixer.insert_after(node, ".nil?");
            });
        }
    }
}

fn is_negation(node: Node<'_>) -> bool {
    node.kind() == Kind::Send && node.is_method("!")
}

/// `allowed_in_returns?`, and `None` where RuboCop fails.
fn is_returned(node: Node<'_>) -> Option<bool> {
    let parent = node.parent();
    if parent.is_some_and(|parent| parent.kind() == Kind::Return) {
        return Some(true);
    }
    let Some(method) = node.ancestors().find_map(defined_method) else {
        return Some(false);
    };
    let last = last_child(method?)?;
    let conditional = node.ancestors().find(|it| it.kind().is_conditional());
    if let Some(conditional) = conditional {
        let containers = [Kind::Pair, Kind::Hash, Kind::Array];
        let around = node.ancestors().find(|it| !it.is_any(&containers))?;
        return Some(match around.kind() {
            Kind::Begin => node.first_line() == around.last_line(),
            _ => last?.last_line() <= conditional.last_line(),
        });
    }
    let last = last?;
    let is_in_array = last.parent().is_some_and(|it| it.kind() == Kind::Array);
    let is_collection = last.is_any(&[Kind::Pair, Kind::Hash]) || is_in_array;
    Some(!is_collection && last.first_line() <= node.first_line())
}

/// The body of a method, or the call of `define_method`. The body may be missing.
fn defined_method(around: Node<'_>) -> Option<Option<Node<'_>>> {
    if around.kind().is_any_def() {
        return Some(around.body());
    }
    let call = around.send_node().filter(|call| {
        around.kind().is_any_block()
            && call.kind() == Kind::Send
            && matches!(
                call.method_name(),
                Some("define_method" | "define_singleton_method")
            )
    })?;
    Some(Some(call))
}

/// `find_last_child`, and `None` where RuboCop fails.
fn last_child(node: Node<'_>) -> Option<Option<Node<'_>>> {
    match node.kind() {
        Kind::Rescue => last_child(node.body()?),
        Kind::Ensure => last_child(node.first_child()?),
        _ => Some(node.children().last()),
    }
}
