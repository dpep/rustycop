//! Adapted from RuboCop's `style/nil_comparison.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::heredoc::ends_in;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/NilComparison", |config| {
        let styles = [("predicate", true), ("comparison", false)];
        let with_predicate = EnforcedStyle::new(config, &styles)?;
        Ok(NilComparison { with_predicate })
    })
}

struct NilComparison {
    with_predicate: EnforcedStyle<bool>,
}

impl Cop for NilComparison {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["==", "===", "nil?"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let (Some(receiver), Some(selector)) = (node.receiver(), node.selector()) else {
            return;
        };
        let wants_predicate = self.with_predicate.chosen();
        let mut arguments = node.arguments();
        let is_other = match (arguments.next(), arguments.next()) {
            (None, None) => !wants_predicate && node.is_method("nil?"),
            (Some(value), None) => {
                wants_predicate && !node.is_method("nil?") && value.kind() == Kind::Nil
            }
            _ => false,
        };
        if !is_other || !wants_predicate && has_comment_before_dot(node, receiver, cx) {
            return;
        }
        let message = match wants_predicate {
            true => "Prefer the use of the `nil?` predicate.",
            false => "Prefer the use of the `==` comparison.",
        };
        cx.offense_with_fix(selector, message, |fixer, cx| {
            let after = Span::new(receiver.span().end, node.span().end);
            if receiver.last_line() != node.last_line() && ends_in(cx, after) {
                return;
            }
            if !wants_predicate {
                fixer.replace(Span::new(after.start, selector.end), " == nil");
                let parent = node.parent();
                let is_receiver = |parent: Node<'_>| {
                    parent.kind().is_call() && parent.receiver().is_some_and(|it| it.is(node))
                };
                if parent.is_some_and(|parent| is_operation(parent) || is_receiver(parent)) {
                    fixer.wrap(node, "(", ")");
                }
            } else if is_operation(receiver) {
                fixer.replace(node, format!("({}).nil?", receiver.source()));
            } else {
                fixer.replace(after, ".nil?");
            }
        });
    }
}

/// `comment_before_dot?`: one at the end of the line counts too.
fn has_comment_before_dot(node: Node<'_>, receiver: Node<'_>, cx: &Cx<'_>) -> bool {
    let Some(dot) = node.loc(Part::Dot) else {
        return false;
    };
    (receiver.last_line()..=cx.line(dot.start)).any(|line| cx.comment_on_line(line).is_some())
}

/// `operator_expression?`
fn is_operation(node: Node<'_>) -> bool {
    use Kind::*;
    match node.kind() {
        And | Or | Irange | Erange | Iflipflop | Eflipflop => true,
        If => node.is_ternary(),
        Send if node.is_operator_method() => {
            !node.is_method("[]") && !node.is_method("[]=") || node.is_assignment()
        }
        _ => node.is_assignment(),
    }
}
