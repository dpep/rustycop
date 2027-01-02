//! Adapted from RuboCop's `lint/array_literal_in_regexp.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Literal, Node, RubyRegex, Value};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/ArrayLiteralInRegexp", |_| Ok(ArrayLiteralInRegexp))
}

struct ArrayLiteralInRegexp;

impl Cop for ArrayLiteralInRegexp {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Regexp])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        for interpolation in node.children().filter(|it| it.kind() == Kind::Begin) {
            let last = interpolation.children().last();
            if let Some(array) = last.filter(|it| it.kind() == Kind::Array) {
                check(interpolation, array, cx);
            }
        }
    }
}

fn check<'a>(interpolation: Node<'a>, array: Node<'a>, cx: &mut Cx<'a>) {
    use Kind::*;
    let is_plain = |it: Node<'_>| it.is_any(&[Str, Sym, Int, Float, True, False, Nil]);
    if !array.children().all(is_plain) {
        let message = "Use alternation or a character class instead of interpolating an array in \
                       a regexp.";
        cx.offense(interpolation, message);
        return;
    }
    let values: Option<Vec<String>> = array.children().map(text).collect();
    let Some(values) = values else {
        cx.hand_over("a value in a regexp that takes Ruby to print");
        return;
    };
    let escaped: Vec<String> = values.iter().map(|it| RubyRegex::escape(it)).collect();
    let (message, pattern) = if values.iter().all(|it| it.chars().count() == 1) {
        (
            "Use a character class instead of interpolating an array in a regexp.",
            format!("[{}]", escaped.concat()),
        )
    } else {
        (
            "Use alternation instead of interpolating an array in a regexp.",
            format!("(?:{})", escaped.join("|")),
        )
    };
    cx.offense_with_fix(interpolation, message, |fixer, _| {
        fixer.replace(interpolation, pattern);
    });
}

/// `value.to_s`, if it can be told.
fn text(node: Node<'_>) -> Option<String> {
    match node.value() {
        None => Some(node.source().to_owned()),
        Some(Literal::Str(text)) => Some(text.to_owned()),
        Some(Literal::Int(number)) => Some(number.to_string()),
        Some(Literal::Float(number)) => Some(Value::Float(number).to_string()),
        Some(Literal::BigInt(number)) => {
            let is_decimal =
                !number.starts_with('0') && number.bytes().all(|it| it.is_ascii_digit());
            is_decimal.then(|| number.to_owned())
        }
        Some(_) => None,
    }
}
