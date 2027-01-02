//! Adapted from RuboCop's `style/redundant_regexp_argument.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::util::is_space;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Value};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/RedundantRegexpArgument", |config| {
        let strings = config.for_cop("Style/StringLiterals");
        let style = strings.get("EnforcedStyle").and_then(Value::as_str);
        Ok(RedundantRegexpArgument {
            prefers_double_quotes: config.is_enabled("Style/StringLiterals")
                && style == Some("double_quotes"),
        })
    })
}

struct RedundantRegexpArgument {
    prefers_double_quotes: bool,
}

impl Cop for RedundantRegexpArgument {
    fn interests(&self) -> Interests {
        Interests::new().calls(&[
            "byteindex",
            "byterindex",
            "gsub",
            "gsub!",
            "partition",
            "rpartition",
            "scan",
            "split",
            "start_with?",
            "sub",
            "sub!",
        ])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let regexp = node.first_argument();
        let Some(regexp) = regexp.filter(|it| it.kind() == Kind::Regexp) else {
            return;
        };
        let has_options = regexp.regopt().is_some_and(|it| !it.source().is_empty());
        if has_options || !is_plain_text(regexp.source()) {
            return;
        }
        let parts = regexp.children().filter_map(Node::str_value);
        let content: String = parts.collect();
        if content == " " {
            return;
        }
        let prefer = self.literal(&content);
        let current = regexp.source();
        let message = format!("Use string `{prefer}` as argument instead of regexp `{current}`.");
        cx.offense_with_fix(regexp, message, |fixer, _| fixer.replace(regexp, prefer));
    }
}

/// `determinist_regexp?`: nothing but `LITERAL_REGEX`
fn is_plain_text(source: &str) -> bool {
    let mut chars = source.chars();
    while let Some(c) = chars.next() {
        let is_plain = match c {
            '\\' => chars
                .next()
                .is_some_and(|c| !"AbBdDgGhHkpPRwWXsSzZ".contains(c) && !c.is_ascii_digit()),
            _ => c.is_ascii_alphanumeric() || is_space(c) || "_-,\"'!#%&<>=;:`~/".contains(c),
        };
        if !is_plain {
            return false;
        }
    }
    true
}

impl RedundantRegexpArgument {
    /// `preferred_argument`
    fn literal(&self, content: &str) -> String {
        let text = without_regexp_escapes(content);
        if text.contains('"') {
            let text = text.replace('\'', r"\'").replace("\\\"", "\"");
            return format!("'{text}'");
        }
        if text.contains(r"\'") {
            return format!("'{}'", escape_single_quotes(&text));
        }
        if text.contains('\'') {
            return format!("'{}'", text.replace('\'', r"\'"));
        }
        if !text.contains('\\') && !self.prefers_double_quotes {
            return format!("'{text}'");
        }
        let mut literal = String::from("\"");
        for (at, c) in text.char_indices() {
            if c == '#' && text[at + 1..].starts_with(['{', '$', '@']) {
                literal.push('\\');
            }
            literal.push(c);
        }
        literal + "\""
    }
}

/// Drops the backslashes that mean nothing in a string.
fn without_regexp_escapes(content: &str) -> String {
    let mut text = String::new();
    let mut chars = content.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            text.push(c);
        } else if let Some(escaped) = chars.next() {
            if "acCefMn\"'\\tbruvx01234567".contains(escaped) {
                text.push('\\');
            }
            text.push(escaped);
        }
    }
    text
}

/// Gives each `'` a backslash that has none of its own.
fn escape_single_quotes(text: &str) -> String {
    let mut escaped = String::new();
    let mut is_escaped = false;
    for c in text.chars() {
        if c == '\'' && !is_escaped {
            escaped.push('\\');
        }
        is_escaped = c == '\\' && !is_escaped;
        escaped.push(c);
    }
    escaped
}
