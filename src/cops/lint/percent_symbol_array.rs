//! Adapted from RuboCop's `lint/percent_symbol_array.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{ConfigError, Cop, CopDef, Cx, Interests, Kind, Node, RubyRegex};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/PercentSymbolArray", |_config| {
        let alphanumeric = RubyRegex::new("[[:alnum:]]").map_err(ConfigError)?;
        Ok(PercentSymbolArray { alphanumeric })
    })
}

struct PercentSymbolArray {
    alphanumeric: RubyRegex,
}

impl Cop for PercentSymbolArray {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Array])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if !node.is_percent_symbol_array() {
            return;
        }
        let is_marked = |symbol: Node<'_>| {
            let name = symbol.name().unwrap_or_default();
            (name.starts_with(':') || name.ends_with(',')) && self.alphanumeric.is_match(name)
        };
        if !node.children().any(is_marked) {
            return;
        }
        let message = "Within `%i`/`%I`, ':' and ',' are unnecessary and may be \
            unwanted in the resulting symbols.";
        cx.offense_with_fix(node, message, |fixer, _| {
            for symbol in node.children() {
                if symbol.source().ends_with(',') {
                    fixer.remove_trailing(symbol, 1);
                }
                if symbol.source().starts_with(':') {
                    fixer.remove_leading(symbol, 1);
                }
            }
        });
    }
}
