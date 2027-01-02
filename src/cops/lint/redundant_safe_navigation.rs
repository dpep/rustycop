//! Adapted from RuboCop's `lint/redundant_safe_navigation.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::allowed_methods::AllowedMethods;
use crate::cops::support::nil_methods::nil_has;
use crate::cops::support::nil_receiver_checker::cannot_be_nil;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Literal, Node, Part, Value};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/RedundantSafeNavigation", |config| {
        let methods = config.get("AdditionalNilMethods");
        let methods = methods.map(Value::strings).into_iter().flatten();
        Ok(RedundantSafeNavigation {
            allowed: AllowedMethods::new(config),
            infers: config.is_on("InferNonNilReceiver"),
            nil_methods: methods.map(str::to_owned).collect(),
        })
    })
}

struct RedundantSafeNavigation {
    allowed: AllowedMethods,
    infers: bool,
    nil_methods: Vec<String>,
}

impl Cop for RedundantSafeNavigation {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Csend, Kind::Or])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if node.kind() == Kind::Or {
            check_default(node, cx);
            return;
        }
        let Some((dot, receiver)) = node.loc(Part::Dot).zip(node.receiver()) else {
            return;
        };
        let message = if self.infers && cannot_be_nil(receiver, &self.nil_methods) {
            "Redundant safe navigation on non-nil receiver (detected by analyzing previous \
             code/method invocations)."
        } else if is_never_nil(receiver) || self.is_checked(node, receiver) {
            "Redundant safe navigation detected, use `.` instead."
        } else {
            return;
        };
        cx.offense_with_fix(dot, message, |fixer, _| fixer.replace(dot, "."));
    }
}

impl RedundantSafeNavigation {
    fn is_checked(&self, node: Node<'_>, receiver: Node<'_>) -> bool {
        if is_converted(receiver) {
            return true;
        }
        let name = node.method_name().unwrap_or_default();
        let is_condition = || {
            node.parent().is_some_and(|parent| {
                let condition = parent.condition();
                condition.is_some_and(|it| it.same_code(node))
                    || parent.is_any(&[Kind::And, Kind::Or])
                    || parent.kind() == Kind::Send && parent.is_negation_method()
            })
        };
        self.allowed.allow(name) && is_condition() && !asks_for_method_of_nil(node)
    }
}

/// `assume_receiver_instance_exists?`
fn is_never_nil(receiver: Node<'_>) -> bool {
    let is_snake_case = |name: &str| {
        name.chars()
            .all(|c| c == '_' || c.is_uppercase() || c.is_numeric())
    };
    match receiver.kind() {
        Kind::Const => !receiver.name().is_some_and(is_snake_case),
        Kind::SelfRef => true,
        Kind::Nil => false,
        _ => receiver.is_literal(),
    }
}

/// `guaranteed_instance?`
fn is_converted(receiver: Node<'_>) -> bool {
    let call = receiver.send_node().unwrap_or(receiver);
    let converts = |name| matches!(name, "to_s" | "to_i" | "to_f" | "to_a" | "to_h");
    call.kind() == Kind::Send && call.method_name().is_some_and(converts)
}

/// `a&.respond_to?(:to_s)`
fn asks_for_method_of_nil(node: Node<'_>) -> bool {
    let mut arguments = node.arguments();
    let (Some(name), None) = (arguments.next(), arguments.next()) else {
        return false;
    };
    node.is_method("respond_to?") && name.kind() == Kind::Sym && name.name().is_some_and(nil_has)
}

/// `a&.to_a || []`
fn check_default<'a>(node: Node<'a>, cx: &mut Cx<'a>) {
    let Some((left, default)) = node.lhs().zip(node.rhs()) else {
        return;
    };
    let call = left.send_node().unwrap_or(left);
    let is_same = match (call.method_name(), default.kind()) {
        (Some("to_h"), Kind::Hash) | (Some("to_a"), Kind::Array) => default.children().is_empty(),
        (Some("to_i"), Kind::Int) => default.value() == Some(Literal::Int(0)),
        (Some("to_f"), Kind::Float) => default.value() == Some(Literal::Float(0.0)),
        (Some("to_s"), Kind::Str) => default.str_value() == Some(""),
        _ => false,
    };
    let has_block = left.kind().is_any_block();
    if !is_same
        || call.kind() != Kind::Csend
        || call.has_arguments()
        || has_block && !call.is_method("to_h")
    {
        return;
    }
    if let Some(dot) = call.loc(Part::Dot) {
        let at = dot.to(node.span());
        let message = "Redundant safe navigation with default literal detected.";
        cx.offense_with_fix(at, message, |fixer, _| {
            fixer.replace(dot, ".");
            fixer.remove(left.span().at_end().to(node.span()));
        });
    }
}
