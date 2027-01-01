//! Adapted from RuboCop's `lint/constant_reassignment.rb` (MIT, Copyright (c) Bozhidar
//! Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};
use std::collections::HashSet;

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/ConstantReassignment", |_| Ok(ConstantReassignment))
}

struct ConstantReassignment;

/// The names in full of the constants defined so far.
#[derive(Default)]
struct Defined(HashSet<String>);

impl Cop for ConstantReassignment {
    fn interests(&self) -> Interests {
        Interests::new()
            .kinds(&[Kind::Class, Kind::Module, Kind::Casgn])
            .sends(&["remove_const"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        match node.kind() {
            Kind::Class | Kind::Module => {
                let is_plain =
                    |around: Node<'_>| around.is_any(&[Kind::Begin, Kind::Module, Kind::Class]);
                if node.ancestors().all(is_plain) {
                    let mut name = modules_around(node);
                    name.extend(node.identifier().map(Name::of));
                    cx.state::<Defined>().0.insert(in_full(&name));
                }
            }
            Kind::Casgn => {
                if !has_fixed_path(node) || !is_simple(node) {
                    return;
                }
                if !cx.state::<Defined>().0.insert(assigned(node)) {
                    let name = Name::of(node).segments.join("::");
                    let message =
                        format!("Constant `{name}` is already assigned in this namespace.");
                    cx.offense(node, message);
                }
            }
            _ => {
                let Some(constant) = removed_constant(node) else {
                    return;
                };
                let mut name = modules_around(node);
                if !name.is_empty() {
                    name.push(Name {
                        is_absolute: false,
                        segments: vec![constant],
                    });
                    cx.state::<Defined>().0.remove(&in_full(&name));
                }
            }
        }
    }
}

/// A constant as it is written.
struct Name<'a> {
    is_absolute: bool,
    segments: Vec<&'a str>,
}

impl<'a> Name<'a> {
    fn of(node: Node<'a>) -> Self {
        let scopes = || std::iter::successors(Some(node), |scope| scope.namespace());
        let names = scopes().filter_map(|scope| match scope.kind() {
            Kind::Const | Kind::Casgn => scope.name(),
            _ => None,
        });
        let mut segments: Vec<&str> = names.collect();
        segments.reverse();
        Self {
            is_absolute: scopes().any(|scope| scope.kind() == Kind::Cbase),
            segments,
        }
    }
}

/// What the modules around a node are called, from the outside.
fn modules_around(node: Node<'_>) -> Vec<Name<'_>> {
    let around = node.ancestors();
    let around = around.filter(|around| around.is_any(&[Kind::Class, Kind::Module]));
    let mut names: Vec<Name<'_>> = around
        .filter_map(|m| m.identifier().map(Name::of))
        .collect();
    names.reverse();
    names
}

/// The name in full of an assigned constant. RuboCop has an absolute one as it is
/// written, with any space in it.
fn assigned(node: Node<'_>) -> String {
    let name = Name::of(node);
    if let Some(scope) = node.namespace().filter(|_| name.is_absolute) {
        let constant = node.name().unwrap_or_default();
        let source = scope.source();
        let inside = source.strip_prefix("::").unwrap_or(source);
        return match scope.kind() {
            Kind::Const => format!("{inside}::{constant}"),
            _ => constant.to_owned(),
        };
    }
    let mut names = modules_around(node);
    names.push(name);
    in_full(&names)
}

/// One name inside the other, as far as it doesn't start again with `::`.
fn in_full(names: &[Name<'_>]) -> String {
    let start = names.iter().rposition(|name| name.is_absolute);
    let names = names[start.unwrap_or(0)..].iter();
    let segments: Vec<&str> = names.flat_map(|n| n.segments.iter().copied()).collect();
    segments.join("::")
}

/// `A::B` or `self::B`, but not `a::B`.
fn has_fixed_path(node: Node<'_>) -> bool {
    let mut scopes = std::iter::successors(node.namespace(), |scope| scope.namespace());
    scopes.all(|scope| scope.is_any(&[Kind::Cbase, Kind::Const, Kind::SelfRef]))
}

fn is_simple(node: Node<'_>) -> bool {
    let is_module = |around: &Node<'_>| !around.is_any(&[Kind::Module, Kind::Class]);
    node.ancestors().take_while(is_module).all(|around| {
        around.is_any(&[Kind::Begin, Kind::Casgn, Kind::Masgn, Kind::Mlhs])
            || around.is_literal()
            || around.kind() == Kind::Send && around.is_method("freeze")
    })
}

/// `A` in `remove_const :A`
fn removed_constant(call: Node<'_>) -> Option<&str> {
    let mut arguments = call.arguments();
    let constant = arguments.next().filter(|_| arguments.next().is_none())?;
    let on_self = call.receiver().is_none_or(|on| on.kind() == Kind::SelfRef);
    match constant.kind() {
        Kind::Sym if on_self => constant.name(),
        Kind::Str if on_self => constant.str_value(),
        _ => None,
    }
}
