//! Adapted from RuboCop's `lint/redundant_type_conversion.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

const CONVERSIONS: [&str; 10] = [
    "to_s", "to_sym", "to_i", "to_f", "to_d", "to_r", "to_c", "to_a", "to_h", "to_set",
];

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/RedundantTypeConversion", |_config| {
        Ok(RedundantTypeConversion)
    })
}

struct RedundantTypeConversion;

impl Cop for RedundantTypeConversion {
    fn interests(&self) -> Interests {
        Interests::new().calls(&CONVERSIONS)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let (Some(mut receiver), Some(name)) = (node.receiver(), node.method_name()) else {
            return;
        };
        while let Some(inner) = receiver.first_child()
            && receiver.kind() == Kind::Begin
            && inner.right_sibling().is_none()
        {
            receiver = inner;
        }
        if !returns_it(receiver, name) || node.has_arguments() {
            return;
        }
        let may_convert_with_block = matches!(name, "to_h" | "to_set");
        if may_convert_with_block && node.parent().is_some_and(|on| on.kind().is_any_block()) {
            return;
        }
        let (Some(dot), Some(selector)) = (node.loc(Part::Dot), node.loc(Part::Selector)) else {
            return;
        };
        let message = format!("Redundant `{name}` detected.");
        cx.offense_with_fix(selector, message, |fixer, _| {
            fixer.remove(dot.to(node.loc(Part::End).unwrap_or(selector)));
        });
    }
}

/// Whether the code's value has the type that the conversion is to.
fn returns_it(code: Node<'_>, conversion: &str) -> bool {
    let is_literal = match conversion {
        "to_s" => code.is_any(&[Kind::Str, Kind::Dstr]),
        "to_sym" => code.is_any(&[Kind::Sym, Kind::Dsym]),
        "to_i" => code.kind() == Kind::Int,
        "to_f" => code.kind() == Kind::Float,
        "to_r" => code.kind() == Kind::Rational,
        "to_c" => code.kind() == Kind::Complex,
        "to_a" => code.kind() == Kind::Array,
        "to_h" => code.kind() == Kind::Hash,
        _ => false,
    };
    if is_literal {
        return true;
    }
    if code.kind().is_call() {
        let called = code.method_name();
        if called == Some(conversion)
            || conversion == "to_s" && matches!(called, Some("inspect" | "to_json"))
        {
            return true;
        }
    }
    constructs(code, conversion) && !code.arguments().any(has_exception_false)
}

/// Whether the code is such as `Integer(a)` or `Array.new`.
fn constructs(code: Node<'_>, conversion: &str) -> bool {
    let on = |name| code.receiver().is_some_and(|on| on.is_global_const(name));
    let called = code.method_name().unwrap_or_default();
    if code.kind() == Kind::Block {
        let call = code.send_node();
        return conversion == "to_h"
            && call.is_some_and(|call| call.kind() == Kind::Send && !call.has_arguments())
            && called == "new"
            && on("Hash");
    }
    if code.kind() != Kind::Send {
        return false;
    }
    let converts = |name| called == name && (code.receiver().is_none() || on("Kernel"));
    match conversion {
        "to_s" => converts("String") || called == "new" && on("String"),
        "to_i" => converts("Integer"),
        "to_f" => converts("Float"),
        "to_d" => converts("BigDecimal"),
        "to_r" => converts("Rational"),
        "to_c" => converts("Complex"),
        "to_a" => converts("Array") || matches!(called, "new" | "[]") && on("Array"),
        "to_h" => converts("Hash") || matches!(called, "new" | "[]") && on("Hash"),
        "to_set" => matches!(called, "new" | "[]") && on("Set"),
        _ => false,
    }
}

/// `exception: false`, without other options.
fn has_exception_false(argument: Node<'_>) -> bool {
    let mut pairs = argument.children();
    let (Some(pair), None) = (pairs.next(), pairs.next()) else {
        return false;
    };
    argument.kind() == Kind::Hash
        && pair.kind() == Kind::Pair
        && pair
            .key()
            .is_some_and(|key| key.kind() == Kind::Sym && key.name() == Some("exception"))
        && pair
            .pair_value()
            .is_some_and(|value| value.kind() == Kind::False)
}
