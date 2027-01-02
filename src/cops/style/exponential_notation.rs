//! Adapted from RuboCop's `style/exponential_notation.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/ExponentialNotation", |config| {
        let styles = [
            ("scientific", Notation::Scientific),
            ("engineering", Notation::Engineering),
            ("integral", Notation::Integral),
        ];
        let style = EnforcedStyle::new(config, &styles)?;
        Ok(ExponentialNotation { style })
    })
}

struct ExponentialNotation {
    style: EnforcedStyle<Notation>,
}

impl Cop for ExponentialNotation {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Float])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some((mantissa, exponent)) = node.source().split_once('e') else {
            return;
        };
        let digits = mantissa.strip_prefix('-').unwrap_or(mantissa);
        let (fits, message) = match self.style.chosen() {
            Notation::Scientific => (is_scientific(digits), "Use a mantissa >= 1 and < 10."),
            Notation::Engineering => (
                is_engineering(digits, exponent),
                "Use an exponent divisible by 3 and a mantissa >= 0.1 and < 1000.",
            ),
            Notation::Integral => (
                is_integral(digits),
                "Use an integer as mantissa, without trailing zero.",
            ),
        };
        if !fits {
            cx.offense(node, message);
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Notation {
    Scientific,
    Engineering,
    Integral,
}

/// `/^[1-9](\.\d*[0-9])?$/`
fn is_scientific(digits: &str) -> bool {
    let (whole, fraction) = digits.split_once('.').unwrap_or((digits, "0"));
    matches!(whole.as_bytes(), [b'1'..=b'9']) && is_number(fraction)
}

fn is_engineering(digits: &str, exponent: &str) -> bool {
    let size = exponent.strip_prefix('-').unwrap_or(exponent);
    let is_multiple = || {
        size.bytes()
            .map(|digit| u32::from(digit - b'0'))
            .sum::<u32>()
            % 3
            == 0
    };
    let whole = digits.bytes().take_while(u8::is_ascii_digit).count();
    let starts_with_zero = match digits.as_bytes() {
        [b'0', next, after, ..] => next.is_ascii_digit() || *after == b'0',
        [b'0', next] => next.is_ascii_digit(),
        _ => false,
    };
    is_number(size) && is_multiple() && whole < 4 && !starts_with_zero
}

/// `/^[1-9](\d*[1-9])?$/`
fn is_integral(digits: &str) -> bool {
    is_number(digits) && !digits.starts_with('0') && !digits.ends_with('0')
}

fn is_number(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())
}
