//! Adapted from RuboCop's `lint/self_assignment.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::ast_with_comments::comments_of;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Value};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/SelfAssignment", |config| {
        let allows = config.get("AllowRBSInlineAnnotation");
        Ok(SelfAssignment {
            allows_annotations: allows.is_some_and(Value::is_truthy),
        })
    })
}

struct SelfAssignment {
    allows_annotations: bool,
}

impl Cop for SelfAssignment {
    fn interests(&self) -> Interests {
        use Kind::*;
        Interests::new().setters().kinds(&[
            Csend, Lvasgn, Ivasgn, Cvasgn, Gvasgn, Casgn, Masgn, OrAsgn, AndAsgn,
        ])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        use Kind::*;
        let (is_useless, annotated) = match node.kind() {
            Send | Csend => (is_setter_useless(node), node.receiver()),
            Casgn => (is_constant_useless(node), node.rhs()),
            Masgn => (
                are_all_useless(node),
                node.lhs()
                    .and_then(|lhs| lhs.assignments().first().copied()),
            ),
            OrAsgn | AndAsgn => (is_operator_useless(node), node.lhs()),
            _ => {
                let is_useless = |value| reads(value, node) && Some(value.source()) == node.name();
                (node.rhs().is_some_and(is_useless), node.rhs())
            }
        };
        if is_useless && !annotated.is_some_and(|node| self.is_annotated(node, cx)) {
            cx.offense(node, "Self-assignment detected.");
        }
    }
}

impl SelfAssignment {
    fn is_annotated<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) -> bool {
        self.allows_annotations
            && comments_of(cx, node)
                .iter()
                .any(|comment| cx.text(*comment).starts_with("#:"))
    }
}

fn same(one: Option<Node<'_>>, other: Option<Node<'_>>) -> bool {
    match (one, other) {
        (Some(one), Some(other)) => one.same_code(other),
        (None, None) => true,
        _ => false,
    }
}

/// The value is the variable that the target assigns.
fn reads(value: Node<'_>, target: Node<'_>) -> bool {
    let kind = match target.kind() {
        Kind::Lvasgn => Kind::Lvar,
        Kind::Ivasgn => Kind::Ivar,
        Kind::Cvasgn => Kind::Cvar,
        Kind::Gvasgn => Kind::Gvar,
        _ => return false,
    };
    value.kind() == kind && value.name() == target.name()
}

fn is_constant_useless(node: Node<'_>) -> bool {
    node.rhs()
        .is_some_and(|value| is_same_constant(node, value))
}

fn is_same_constant(target: Node<'_>, value: Node<'_>) -> bool {
    value.kind() == Kind::Const
        && target.name() == value.name()
        && same(target.namespace(), value.namespace())
}

fn are_all_useless(node: Node<'_>) -> bool {
    let (Some(targets), Some(values)) = (node.lhs(), node.rhs()) else {
        return false;
    };
    values.kind() == Kind::Array
        && targets.children().count() == values.children().count()
        && targets
            .children()
            .zip(values.children())
            .all(|(target, value)| reads(value, target))
}

fn is_operator_useless(node: Node<'_>) -> bool {
    let (Some(target), Some(value)) = (node.lhs(), node.rhs()) else {
        return false;
    };
    match target.kind() {
        Kind::Casgn => is_same_constant(target, value),
        Kind::Send | Kind::Csend => {
            value.kind() == target.kind()
                && value.method_name() == target.method_name()
                && same(value.receiver(), target.receiver())
                && are_same_arguments(target, value, target.arguments().count())
        }
        _ => reads(value, target),
    }
}

/// `a.b = a.b` and `a[b] = a[b]`
fn is_setter_useless(node: Node<'_>) -> bool {
    let Some(value) = node.last_argument() else {
        return false;
    };
    let keys = node.arguments().count() - 1;
    if node.is_method("[]=") {
        return value.is_method("[]")
            && same(node.receiver(), value.receiver())
            && are_same_arguments(node, value, keys);
    }
    let name = |node: Node<'_>| node.method_name().unwrap_or_default().to_owned();
    keys == 0
        && node.is_assignment_method()
        && value.kind().is_call()
        && !value.has_arguments()
        && name(node).strip_suffix('=') == Some(&name(value))
        && same(node.receiver(), value.receiver())
}

/// The first `count` of `target` are all that `value` has, and none of them is a call,
/// which may give something else the second time.
fn are_same_arguments(target: Node<'_>, value: Node<'_>, count: usize) -> bool {
    let mut pairs = target.arguments().take(count).zip(value.arguments());
    value.arguments().count() == count
        && pairs.all(|(one, other)| !one.kind().is_call() && one.same_code(other))
}
