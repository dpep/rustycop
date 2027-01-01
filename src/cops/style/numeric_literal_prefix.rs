//! Adapted from RuboCop's `style/numeric_literal_prefix.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/NumericLiteralPrefix", |config| {
        let styles = [("zero_with_o", false), ("zero_only", true)];
        let style = EnforcedStyle::of(config, "EnforcedOctalStyle", &styles)?;
        Ok(NumericLiteralPrefix {
            is_zero_only: style.chosen(),
        })
    })
}

struct NumericLiteralPrefix {
    is_zero_only: bool,
}

impl Cop for NumericLiteralPrefix {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Int])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let source = node.source();
        let number = source.strip_prefix(['+', '-']).unwrap_or(source);
        // This cuts a hexadecimal number too.
        let integer = number.split(['e', 'E']).next().unwrap_or_default();
        let Some(rest) = integer.strip_prefix('0') else {
            return;
        };
        let is_octal = |rest: &str| is_made_of(rest, |byte| matches!(byte, b'0'..=b'7'));
        let (old, new, message) = match rest.bytes().next() {
            Some(b'o' | b'O') if self.is_zero_only && is_octal(&rest[1..]) => {
                (2, "0", "Use 0 for octal literals.")
            }
            Some(b'O') if !self.is_zero_only && is_octal(&rest[1..]) => {
                (2, "0o", "Use 0o for octal literals.")
            }
            _ if !self.is_zero_only && is_octal(rest) => (1, "0o", "Use 0o for octal literals."),
            Some(b'X') if is_made_of(&rest[1..], |b| matches!(b, b'0'..=b'9' | b'A'..=b'F')) => {
                (2, "0x", "Use 0x for hexadecimal literals.")
            }
            Some(b'B') if is_made_of(&rest[1..], |b| matches!(b, b'0' | b'1')) => {
                (2, "0b", "Use 0b for binary literals.")
            }
            Some(b'd' | b'D') if is_made_of(&rest[1..], |b| b.is_ascii_digit()) => {
                (2, "", "Do not use prefixes for decimal literals.")
            }
            _ => return,
        };
        cx.offense_with_fix(node, message, |fixer, _| {
            let start = node.span().end - number.len() as u32;
            let digits = &number[old..];
            fixer.replace(Span::new(start, node.span().end), format!("{new}{digits}"));
        });
    }
}

fn is_made_of(digits: &str, is_one: impl Fn(u8) -> bool) -> bool {
    !digits.is_empty() && digits.bytes().all(is_one)
}
