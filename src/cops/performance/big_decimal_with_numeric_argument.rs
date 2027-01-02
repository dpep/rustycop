//! Adapted from rubocop-performance's `performance/big_decimal_with_numeric_argument.rb` (MIT, Copyright (c) 2012-26 Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

const TO_STRING: &str = "Convert float literal to string and pass it to `BigDecimal`.";
const TO_INTEGER: &str = "Convert string literal to integer and pass it to `BigDecimal`.";

pub(crate) fn def() -> CopDef {
    CopDef::new("Performance/BigDecimalWithNumericArgument", |_| {
        Ok(BigDecimalWithNumericArgument)
    })
    .min_ruby(3, 1)
}

struct BigDecimalWithNumericArgument;

impl Cop for BigDecimalWithNumericArgument {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["BigDecimal", "to_d"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let is_to_d = node.is_method("to_d");
        let number = match (is_to_d, node.receiver()) {
            (true, receiver) => receiver,
            (false, None) => node.first_argument(),
            (false, Some(_)) => None,
        };
        let Some(number) = number.filter(|it| it.is_any(&[Kind::Float, Kind::Str])) else {
            return;
        };
        if number.kind() == Kind::Float {
            cx.offense_with_fix(number, TO_STRING, |fixer, _| {
                if is_to_d {
                    let mut code = format!("BigDecimal('{}'", number.source());
                    for argument in node.arguments() {
                        code.extend([", ", argument.source()]);
                    }
                    fixer.replace(node, code + ")");
                } else {
                    fixer.wrap(number, "'", "'");
                }
            });
            return;
        }
        let Some(text) = number.str_value() else {
            return cx.hand_over("a number is in a string that isn't UTF-8");
        };
        if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
            return;
        }
        cx.offense_with_fix(number, TO_INTEGER, |fixer, _| {
            if is_to_d {
                fixer.replace(node, format!("{text}.to_d"));
            } else {
                fixer.replace(number, text);
            }
        });
    }
}
