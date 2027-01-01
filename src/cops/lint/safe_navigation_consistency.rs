//! Adapted from RuboCop's `lint/safe_navigation_consistency.rb` (MIT, Copyright (c)
//! Bozhidar Batsov).

use crate::cops::support::nil_methods::NilMethods;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/SafeNavigationConsistency", |config| {
        let nil_methods = NilMethods::new(config);
        Ok(SafeNavigationConsistency { nil_methods })
    })
}

struct SafeNavigationConsistency {
    nil_methods: NilMethods,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Dot {
    Plain,
    Safe,
}

impl Cop for SafeNavigationConsistency {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::And, Kind::Or])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let mut operands = Vec::new();
        collect_operands(node, &mut operands);
        // Without a `&.` there is nothing to be consistent with.
        if !operands.iter().any(|operand| operand.kind() == Kind::Csend) {
            return;
        }
        let mut groups: Vec<(&str, Vec<Node<'a>>)> = Vec::new();
        for operand in operands {
            let receiver = operand.receiver().map_or("", Node::source);
            match groups.iter_mut().find(|(other, _)| *other == receiver) {
                Some((_, group)) => group.push(operand),
                None => groups.push((receiver, vec![operand])),
            }
        }
        for (_, group) in groups {
            self.check(&group, cx);
        }
    }
}

impl SafeNavigationConsistency {
    /// Calls on the same object.
    fn check<'a>(&self, calls: &[Node<'a>], cx: &mut Cx<'a>) {
        let Some((dot, start)) = self.consistent_dot(calls) else {
            return;
        };
        for (index, &call) in calls.iter().enumerate().skip(start) {
            let is_right = match dot {
                Dot::Plain => call.is_dot() || call.is_operator_method(),
                Dot::Safe => call.is_safe_navigation(),
            };
            let is_sure = || {
                calls[..index]
                    .iter()
                    .any(|guard| is_guaranteed(*guard, call))
            };
            if is_right || dot == Dot::Plain && !is_sure() {
                continue;
            }
            let (message, code) = match dot {
                Dot::Plain => ("Use `.` instead of unnecessary `&.`.", "."),
                Dot::Safe => ("Use `&.` for consistency with safe navigation.", "&."),
            };
            if call.is_operator_method() {
                cx.offense(call, message);
            } else if let Some(at) = call.loc(Part::Dot) {
                cx.offense_with_fix(at, message, |fixer, _| fixer.replace(at, code));
            }
        }
    }

    /// The dot that the calls from an index on should have: `find_consistent_parts`.
    fn consistent_dot(&self, calls: &[Node<'_>]) -> Option<(Dot, usize)> {
        let first = |operator: Kind, wants: &dyn Fn(Node<'_>) -> bool| {
            calls.iter().position(|&call| {
                call.parent()
                    .is_some_and(|parent| parent.kind() == operator)
                    && wants(call)
            })
        };
        let is_safe = |call: Node<'_>| call.kind() == Kind::Csend;
        let needs_object = |call: Node<'_>| {
            !is_safe(call)
                && !call
                    .method_name()
                    .is_some_and(|name| self.nil_methods.has(name))
        };
        let safe_in_and = first(Kind::And, &is_safe);
        let safe_in_or = first(Kind::Or, &is_safe);
        let plain_in_and = first(Kind::And, &needs_object);
        let plain_in_or = first(Kind::Or, &needs_object);

        if let (Some(and), Some(or)) = (safe_in_and, safe_in_or)
            && and < or
        {
            return None;
        }
        if let Some(safe) = safe_in_and {
            let first = plain_in_and.map_or(safe, |plain| plain.min(safe));
            return Some((Dot::Plain, first + 1));
        }
        let safe = safe_in_or?;
        if let Some(plain) = plain_in_or {
            return Some(if plain < safe {
                (Dot::Plain, plain + 1)
            } else {
                (Dot::Safe, safe + 1)
            });
        }
        let plain = plain_in_and.filter(|&plain| plain < safe);
        plain.map(|_| (Dot::Plain, safe))
    }
}

/// The calls that `and` and `or` join, without those in parentheses.
fn collect_operands<'a>(node: Node<'a>, operands: &mut Vec<Node<'a>>) {
    for operand in node.children() {
        if operand.is_any(&[Kind::And, Kind::Or]) {
            collect_operands(operand, operands);
        } else if operand.kind().is_call() {
            operands.push(operand);
        }
    }
}

/// When the operand runs, the guard has shown that the object isn't `nil`.
fn is_guaranteed(guard: Node<'_>, operand: Node<'_>) -> bool {
    // The operators around the guard, up to the one that the operand is under too.
    let mut inner = Vec::new();
    let mut child = guard;
    let common = loop {
        let Some(around) = child.parent() else {
            return false;
        };
        if around.contains(operand) {
            break around;
        }
        inner.push((around, child));
        child = around;
    };
    // What that operator is to the guard: `Some(true)` if the operand needs it to be
    // truthy, and `None` once that no longer says anything.
    let mut truthy = Some(common.kind() == Kind::And);
    for (operator, child) in inner.into_iter().rev() {
        let decides = operator.kind() == Kind::And;
        let is_left = operator.lhs().is_some_and(|lhs| lhs.is(child));
        if truthy != Some(decides) {
            if !is_left {
                return false;
            }
            truthy = None;
        }
    }
    guard.kind() != Kind::Csend || truthy == Some(true)
}
