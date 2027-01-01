//! Numbers that no machine number holds, by what they're worth.

/// Whether two integers, two rationals or two imaginaries are equal, however each is written:
/// `1.50r` is `1.5r`. As for Ruby's `eql?`, `2i` isn't `2.0i`.
pub(super) fn same_number(a: &str, b: &str) -> bool {
    a == b || Exact::of(a) == Exact::of(b)
}

#[derive(PartialEq)]
enum Exact {
    Float(f64),
    Decimal {
        is_rational: bool,
        is_negative: bool,
        /// Base 2^32, lowest first.
        digits: Vec<u32>,
        /// How many of its decimals come after the point.
        scale: usize,
    },
}

impl Exact {
    fn of(code: &str) -> Exact {
        let code = code.replace('_', "").to_ascii_lowercase();
        let number = code.trim_end_matches(['r', 'i']);
        let is_rational = code[number.len()..].contains('r');
        let unsigned = number.trim_start_matches(['-', '+']);
        let (radix, unsigned) = match unsigned.as_bytes() {
            [b'0', b'x', ..] => (16, &unsigned[2..]),
            [b'0', b'b', ..] => (2, &unsigned[2..]),
            [b'0', b'o', ..] => (8, &unsigned[2..]),
            [b'0', b'd', ..] => (10, &unsigned[2..]),
            [b'0', b'0'..=b'7', ..] => (8, unsigned),
            _ => (10, unsigned),
        };
        if radix == 10
            && !is_rational
            && unsigned.contains(['.', 'e'])
            && let Ok(float) = number.parse()
        {
            return Exact::Float(float);
        }
        let (whole, decimals) = unsigned.split_once('.').unwrap_or((unsigned, ""));
        let decimals = decimals.trim_end_matches('0');
        let mut digits = Vec::new();
        for digit in whole.chars().chain(decimals.chars()) {
            push_digit(&mut digits, radix, digit.to_digit(radix).unwrap_or(0));
        }
        Exact::Decimal {
            is_rational,
            is_negative: number.starts_with('-') && !digits.is_empty(),
            digits,
            scale: decimals.len(),
        }
    }
}

/// `number * radix + digit`
fn push_digit(number: &mut Vec<u32>, radix: u32, digit: u32) {
    let mut carry = u64::from(digit);
    for part in number.iter_mut() {
        carry += u64::from(*part) * u64::from(radix);
        *part = carry as u32;
        carry >>= 32;
    }
    if carry > 0 {
        number.push(carry as u32);
    }
}
