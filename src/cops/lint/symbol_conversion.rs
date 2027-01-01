//! Adapted from RuboCop's `lint/symbol_conversion.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::ignored_node::{ignore_node, is_ignored_node};
use crate::cops::support::util::inspect_symbol;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/SymbolConversion", |config| {
        let styles = [("strict", true), ("consistent", false)];
        Ok(SymbolConversion {
            is_strict: EnforcedStyle::new(config, &styles)?.chosen(),
        })
    })
}

struct SymbolConversion {
    is_strict: bool,
}

impl Cop for SymbolConversion {
    fn interests(&self) -> Interests {
        let interests = Interests::new().sends(&["to_sym", "intern"]);
        if self.is_strict {
            interests.kinds(&[Kind::Sym])
        } else {
            interests.kinds(&[Kind::Sym, Kind::Hash])
        }
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        match node.kind() {
            Kind::Sym => self.check_symbol(node, cx),
            Kind::Hash => self.check_hash(node, cx),
            _ => {
                if let Some(symbol) = node.receiver().and_then(converted) {
                    report(node, symbol, cx);
                }
            }
        }
    }
}

impl SymbolConversion {
    fn check_symbol<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let source = node.source();
        if self.is_strict && !may_have_quotes(source) {
            return;
        }
        let Some(name) = node.name() else {
            return;
        };
        if is_ignored_node(cx, node) || self.is_right(source, &inspect_symbol(name)) {
            return;
        }
        let parent = node.parent();
        match parent.map(Node::kind) {
            Some(Kind::Alias) => {}
            Some(Kind::Array) if parent.is_some_and(Node::is_percent_literal) => {}
            // RuboCop compares by value: the second `a` of `a: :a` is a key as well.
            Some(Kind::Pair)
                if parent
                    .and_then(Node::key)
                    .is_some_and(|key| key.same_code(node)) =>
            {
                self.check_key(node, cx);
            }
            _ => report(node, inspect_symbol(name), cx),
        }
    }

    fn check_hash<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let keys = node.pairs().filter_map(Node::key);
        let keys: Vec<Node<'a>> = keys.filter(|key| key.kind() == Kind::Sym).collect();
        let needs_quotes = |key: Node<'_>| {
            let code = key.name().map(inspect_symbol);
            code.is_some_and(|code| code.starts_with(":\"") || code.ends_with('='))
        };
        if !keys.iter().any(|key| needs_quotes(*key)) {
            for key in keys {
                self.check_key(key, cx);
            }
            return;
        }
        for key in keys {
            ignore_node(cx, key);
            let quoted = format!("\"{}\"", key.name().unwrap_or_default());
            if needs_quotes(key)
                || key.parent().is_some_and(Node::is_value_omission)
                || self.is_right(key.source(), &quoted)
            {
                continue;
            }
            let message = format!(
                "Symbol hash key should be quoted for consistency; use `{quoted}:` instead."
            );
            cx.offense_with_fix(key, message, |fixer, _| fixer.replace(key, quoted));
        }
    }

    /// `correct_hash_key`
    fn check_key<'a>(&self, key: Node<'a>, cx: &mut Cx<'a>) {
        // An operator can't be written without quotes before a colon.
        let is_word = |c: char| c.is_ascii_alphanumeric() || c == '_';
        let Some(name) = key.name().filter(|name| name.starts_with(is_word)) else {
            return;
        };
        let code = inspect_symbol(name);
        let has_colon = key.parent().is_some_and(Node::has_colon);
        let code = match code.strip_prefix(':') {
            Some(bare) if has_colon => bare,
            _ => &code,
        };
        if self.is_right(key.source(), code) {
            return;
        }
        let colon = if has_colon { ":" } else { "" };
        let message = format!("Unnecessary symbol conversion; use `{code}{colon}` instead.");
        cx.offense_with_fix(key, message, |fixer, _| fixer.replace(key, code));
    }

    /// `properly_quoted?`
    fn is_right(&self, source: &str, code: &str) -> bool {
        if self.is_strict && (!has_quotes(source) || code.ends_with('=')) {
            return true;
        }
        source == code || source.replace('"', "\\\"").replace('\'', "\"") == code
    }
}

/// Whether it isn't just a name, with a colon or without. Most are.
fn may_have_quotes(symbol: &str) -> bool {
    let mut start = symbol.bytes().take(2);
    start.any(|byte| matches!(byte, b'"' | b'\'' | b'%'))
}

fn has_quotes(source: &str) -> bool {
    source.contains(['\'', '"'])
}

/// The symbol that `to_sym` makes of a literal: `symbol_conversion_correction`.
fn converted(literal: Node<'_>) -> Option<String> {
    match literal.kind() {
        Kind::Str => literal.str_value().map(inspect_symbol),
        Kind::Sym => literal.name().map(inspect_symbol),
        Kind::Dstr if !literal.is_heredoc() => {
            if literal.loc_is(Part::Begin, "\"") {
                let source = literal.source();
                return Some(format!(":{source}"));
            }
            Some(format!(":\"{}\"", value_of(literal)?))
        }
        _ => None,
    }
}

/// `DstrNode#value`: what isn't a string is as in the code.
fn value_of(string: Node<'_>) -> Option<String> {
    let parts = string.children().map(|part| match part.kind() {
        Kind::Str => part.str_value().map(str::to_owned),
        Kind::Dstr => value_of(part),
        _ => Some(part.source().to_owned()),
    });
    parts.collect()
}

fn report<'a>(node: Node<'a>, symbol: String, cx: &mut Cx<'a>) {
    let message = format!("Unnecessary symbol conversion; use `{symbol}` instead.");
    cx.offense_with_fix(node, message, |fixer, _| fixer.replace(node, symbol));
}
