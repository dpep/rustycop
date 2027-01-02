//! Adapted from RuboCop's `style/quoted_symbols.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::string_literals_help::Quotes;
use crate::cops::support::util::{inspect, to_string_literal};
use crate::plugin::{ConfigError, Cop, CopDef, Cx, Interests, Kind, Node, RubyRegex, Value};
use std::sync::LazyLock;

const SINGLE: &str = "single_quotes";
const DOUBLE: &str = "double_quotes";

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/QuotedSymbols", |config| {
        let strings = config.for_cop("Style/StringLiterals");
        let style = match config.get("EnforcedStyle").and_then(Value::as_str) {
            Some("same_as_string_literals") if !config.is_enabled("Style/StringLiterals") => {
                Some(SINGLE)
            }
            Some("same_as_string_literals") => strings.get("EnforcedStyle").and_then(Value::as_str),
            style => style,
        };
        let style = match style {
            Some(SINGLE) => Quotes::Single,
            Some(DOUBLE) => Quotes::Double,
            _ => return Err(ConfigError("EnforcedStyle names no quotes".into())),
        };
        Ok(QuotedSymbols { style })
    })
}

struct QuotedSymbols {
    style: Quotes,
}

impl Cop for QuotedSymbols {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Sym])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let source = node.source();
        if !is_quoted(source) {
            return;
        }
        let pair = node.parent().filter(|it| it.kind() == Kind::Pair);
        // RuboCop compares code, so the value of `"a": :"a"` is a key too.
        let pair = pair.filter(|it| it.key().is_some_and(|key| key.same_code(node)));
        let quoted = if pair.is_some() { source } else { &source[1..] };
        let (message, own, other) = match self.style {
            Quotes::Single => (
                "Prefer single-quoted symbols when you don't need string interpolation or \
                 special symbols.",
                SINGLE,
                DOUBLE,
            ),
            Quotes::Double => (
                "Prefer double-quoted symbols unless you need single quotes to avoid extra \
                 backslashes for escaping.",
                DOUBLE,
                SINGLE,
            ),
        };
        if !self.style.are_wrong_for(quoted) && !self.could_be_double(source) {
            cx.style_detected("EnforcedStyle", &[own]);
            return;
        }
        cx.offense_with_fix(node, message, |fixer, cx| {
            cx.style_detected("EnforcedStyle", &[other]);
            let symbol = if pair.is_some_and(Node::has_colon) {
                self.with_right_quotes(inside(source, 1))
            } else {
                format!(":{}", self.with_right_quotes(inside(source, 2)))
            };
            fixer.replace(node, symbol);
        });
    }
}

impl QuotedSymbols {
    /// `invalid_double_quotes?`
    fn could_be_double(&self, source: &str) -> bool {
        static NEEDS_ITS_QUOTES: LazyLock<RubyRegex> = LazyLock::new(|| {
            let pattern = r#""|(?<!\\)\\[aAbcdefkMnprsStuUxzZ0-7]|\#[@{$]"#;
            RubyRegex::new(pattern).expect("the pattern is fixed")
        });
        self.style == Quotes::Double && !NEEDS_ITS_QUOTES.is_match(source)
    }

    /// `correct_quotes`
    fn with_right_quotes(&self, text: &str) -> String {
        match self.style {
            Quotes::Single => to_string_literal(text)
                .replace(r"\\", r"\")
                .replace("\\\"", "\""),
            Quotes::Double => inspect(&text.replace("\\'", "'")).replace(r"\\", r"\"),
        }
    }
}

/// `"a"`, with or without a `:`
fn is_quoted(source: &str) -> bool {
    let quoted = source.strip_prefix(':').unwrap_or(source).as_bytes();
    matches!(quoted, [first @ (b'\'' | b'"'), .., last] if first == last)
}

/// Without the last character and so many at the start.
fn inside(source: &str, first: usize) -> &str {
    let start = source.char_indices().nth(first).map(|(at, _)| at);
    start
        .and_then(|start| source.get(start..source.len() - 1))
        .unwrap_or_default()
}
