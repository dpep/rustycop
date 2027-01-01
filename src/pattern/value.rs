//! Ruby's `===` on what patterns compare.

use super::Arg;
use super::parse::Literal as Written;
use crate::tree::{Literal, Slot};

impl Written {
    /// `literal === slot`
    pub(super) fn accepts(&self, slot: Slot<'_>) -> bool {
        match (self, slot) {
            (Written::Symbol(name), Slot::Name(other)) => **name == *other,
            (Written::Str(text), Slot::Value(Literal::Str(other))) => **text == *other,
            (Written::Int(a), Slot::Value(Literal::Int(b))) => *a == b,
            (Written::Int(a), Slot::Value(b)) => as_f64(b) == Some(*a as f64),
            (Written::Float(a), Slot::Value(b)) => as_f64(b) == Some(*a),
            (Written::BigInt(a), Slot::Value(Literal::BigInt(b))) => {
                same_digits(a, b).unwrap_or(false)
            }
            _ => false,
        }
    }

    /// Whether `Set[literal]` holds it: there, `1` and `1.0` differ.
    pub(super) fn is_member(&self, slot: Slot<'_>) -> bool {
        match (self, slot) {
            (Written::Int(_), Slot::Value(Literal::Float(_)))
            | (Written::Float(_), Slot::Value(Literal::Int(_))) => false,
            _ => self.accepts(slot),
        }
    }

    pub(super) fn as_arg<'a>(&self) -> Arg<'_, 'a> {
        match self {
            Written::Symbol(name) => Arg::Name(name),
            Written::Str(text) | Written::BigInt(text) => Arg::Str(text),
            Written::Int(number) => Arg::Slot(Slot::Value(Literal::Int(*number))),
            Written::Float(number) => Arg::Slot(Slot::Value(Literal::Float(*number))),
        }
    }
}

/// Whether two decimal integers are equal. The second is as Ruby code has it.
fn same_digits(digits: &str, code: &str) -> Option<bool> {
    let code = code.replace('_', "").to_ascii_lowercase();
    let body = code.trim_start_matches(['-', '+']);
    let prefixed = body.starts_with('0') && body.len() > 1;
    if prefixed && !body.starts_with("0d") {
        // Octal, hex and binary: no pattern writes those.
        return None;
    }
    let minus = if code.starts_with('-') { "-" } else { "" };
    let body = body.trim_start_matches("0d").trim_start_matches('0');
    Some(digits == format!("{minus}{body}"))
}

/// A number's value. Precise enough to compare with what a pattern writes.
pub(super) fn as_f64(value: Literal<'_>) -> Option<f64> {
    let parse = |text: &str| text.replace('_', "").parse().ok();
    match value {
        Literal::Int(number) => Some(number as f64),
        Literal::Float(number) => Some(number),
        Literal::BigInt(text) => parse(text),
        Literal::Rational(text) => parse(text.strip_suffix('r')?),
        // Zero is the only one that equals a real number.
        Literal::Complex(text) => {
            let digits = text.trim_end_matches(['r', 'i']);
            parse(digits).filter(|number| *number == 0.0)
        }
        Literal::Str(_) | Literal::Bytes(_) => None,
    }
}

/// `a === b` for two things found in trees.
pub(super) fn case_eq(a: Slot<'_>, b: Slot<'_>) -> bool {
    match (a, b) {
        (Slot::Node(a), Slot::Node(b)) => a.same_code(b),
        (Slot::Nil, Slot::Nil) => true,
        (Slot::Name(a), Slot::Name(b)) => a == b,
        (Slot::Value(a), Slot::Value(b)) => {
            a == b || {
                let numbers = as_f64(a).zip(as_f64(b));
                // Large integers that differ can round to the same float.
                let exact = matches!((a, b), (Literal::Int(_), Literal::Int(_)));
                !exact && numbers.is_some_and(|(a, b)| a == b)
            }
        }
        _ => false,
    }
}
