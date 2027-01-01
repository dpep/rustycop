//! Adapted from RuboCop's `style/numeric_literals.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::util::is_space;
use crate::plugin::{ConfigError, Cop, CopDef, Cx, Interests, Kind, Node, RubyRegex, Value};

const MESSAGE: &str =
    "Use underscores(_) as thousands separator and separate every 3 digits with them.";

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/NumericLiterals", |config| {
        let list = |option| {
            config
                .get(option)
                .and_then(Value::as_list)
                .unwrap_or_default()
        };
        let number = |value: &Value| match value {
            Value::Int(number) => number.to_string(),
            value => value.as_str().unwrap_or_default().to_owned(),
        };
        let patterns = ["AllowedPatterns", "IgnoredPatterns"];
        let patterns = patterns.into_iter().flat_map(list).map(whole);
        Ok(NumericLiterals {
            min_digits: config.get("MinDigits").and_then(Value::as_int).unwrap_or(0),
            is_strict: config.get("Strict").is_some_and(Value::is_truthy),
            allowed: list("AllowedNumbers").iter().map(number).collect(),
            patterns: patterns.collect::<Result<_, _>>()?,
        })
    })
}

/// A pattern that the whole number has to match.
fn whole(pattern: &Value) -> Result<RubyRegex, ConfigError> {
    let source = match pattern {
        Value::Regexp(literal) => {
            let (source, flags) = literal.rsplit_once('/').unwrap_or((literal, ""));
            let source = source.strip_prefix('/').unwrap_or(source);
            let flags: String = flags.chars().filter(|flag| "mix".contains(*flag)).collect();
            format!("(?{flags}:{source})")
        }
        value => value.as_str().unwrap_or_default().to_owned(),
    };
    RubyRegex::new(&format!(r"\A{source}\z"))
        .map_err(|error| ConfigError(format!("AllowedPatterns: {error}")))
}

struct NumericLiterals {
    min_digits: i64,
    is_strict: bool,
    allowed: Vec<String>,
    patterns: Vec<RubyRegex>,
}

impl Cop for NumericLiterals {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Int, Kind::Float])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let source = node.source();
        let digits = integer_part(source.strip_prefix(['+', '-']).unwrap_or(source));
        let is_allowed = || {
            self.allowed.iter().any(|allowed| allowed == digits)
                || self.patterns.iter().any(|allowed| allowed.is_match(digits))
        };
        // `__LINE__` is a number too.
        if !digits.starts_with(|c| matches!(c, '1'..='9'))
            || (digits.len() as i64) < self.min_digits
            || is_allowed()
        {
            return;
        }
        let is_plain = digits.bytes().all(|byte| byte.is_ascii_digit());
        if !is_plain && !self.has_bad_group(digits) {
            return;
        }
        cx.offense_with_fix(node, MESSAGE, |fixer, cx| {
            if is_plain {
                cx.exclude_limit("MinDigits", digits.len() as i64 + 1);
            } else {
                cx.no_acceptable_style();
            }
            fixer.replace(node, format_number(source));
        });
    }
}

impl NumericLiterals {
    /// A group of more than three digits, or of fewer. Only when strict may the last one
    /// be short.
    fn has_bad_group(&self, digits: &str) -> bool {
        let groups: Vec<&str> = digits.split('_').collect();
        let is_short = |(n, group): (usize, &&str)| {
            n > 0 && group.len() < 3 && (self.is_strict || n + 1 < groups.len())
        };
        groups.iter().any(|group| group.len() > 3) || groups.iter().enumerate().any(is_short)
    }
}

fn integer_part(number: &str) -> &str {
    number.split(['e', 'E', '.']).next().unwrap_or(number)
}

fn format_number(source: &str) -> String {
    let source: String = source.chars().filter(|c| !is_space(*c)).collect();
    let whole = integer_part(&source);
    let digits: Vec<char> = whole.chars().filter(char::is_ascii_digit).collect();
    let mut formatted = String::new();
    if whole.starts_with('-') {
        formatted.push('-');
    }
    for (n, digit) in digits.iter().enumerate() {
        if n > 0 && (digits.len() - n) % 3 == 0 {
            formatted.push('_');
        }
        formatted.push(*digit);
    }
    formatted + &source[whole.len()..]
}
