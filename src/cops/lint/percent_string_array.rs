//! Adapted from RuboCop's `lint/percent_string_array.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::range_help::contents;
use crate::plugin::{
    ConfigError, Cop, CopDef, Cx, Interests, Kind, Literal, Node, Part, RubyRegex,
};

const MESSAGE: &str = "Within `%w`/`%W`, quotes and ',' are unnecessary and may be unwanted in \
                       the resulting strings.";
const SPLIT: &str = "Within `%w`/`%W`, quoted strings are split at whitespace; use an array \
                     literal instead.";

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/PercentStringArray", |_| {
        let regex = |source| RubyRegex::new(source).map_err(ConfigError);
        Ok(PercentStringArray {
            quotes_or_commas: regex(r#",$|^'.*'$|^".*"$"#)?,
            alphanumeric: regex("[[:alnum:]]")?,
            leading: regex(r#"^['"]"#)?,
            trailing: regex(r#"['"]?,?$"#)?,
        })
    })
}

struct PercentStringArray {
    quotes_or_commas: RubyRegex,
    alphanumeric: RubyRegex,
    leading: RubyRegex,
    trailing: RubyRegex,
}

impl Cop for PercentStringArray {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Array])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if !node.is_percent_string_array() || !node.source().contains(['\'', '"', ',']) {
            return;
        }
        if is_split(node) {
            cx.offense_with_fix(node, SPLIT, |fixer, cx| {
                let inside = contents(node).map_or("", |inside| cx.text(inside));
                let list = format!("[{inside}]");
                if is_string_array(&list, cx) {
                    fixer.replace(node, list);
                }
            });
        } else if node.children().any(|item| self.has_quotes_or_comma(item)) {
            cx.offense_with_fix(node, MESSAGE, |fixer, _| {
                for item in node.children() {
                    let source = item.source();
                    if let Some((start, end)) = self.trailing.find(source).filter(|(a, b)| a < b) {
                        let size = source[start..end].chars().count();
                        fixer.remove_trailing(item, size as u32);
                    }
                    if self.leading.is_match(source) {
                        fixer.remove_leading(item, 1);
                    }
                }
            });
        }
    }
}

impl PercentStringArray {
    fn has_quotes_or_comma(&self, item: Node<'_>) -> bool {
        let text = match item.value() {
            Some(Literal::Str(text)) => text.into(),
            Some(Literal::Bytes(bytes)) => String::from_utf8_lossy(bytes),
            _ => return false,
        };
        self.alphanumeric.is_match(&text) && self.quotes_or_commas.is_match(&text)
    }
}

/// An item starts with a quote, and one after it has the quote that closes it.
fn is_split(node: Node<'_>) -> bool {
    let mut open = Vec::new();
    for item in node.children() {
        let source = item.source();
        let source = source.strip_suffix(',').unwrap_or(source);
        let closes = |quote: &char| {
            source.ends_with(*quote) && (source.len() == 1 || !source.starts_with(*quote))
        };
        if open.iter().any(closes) {
            return true;
        }
        let quote = source.chars().next().filter(|c| matches!(c, '\'' | '"'));
        open.extend(quote.filter(|quote| source.len() > 1 && !source.ends_with(*quote)));
    }
    false
}

fn is_string_array(code: &str, cx: &Cx<'_>) -> bool {
    let is_quoted =
        |item: Node<'_>| item.is_any(&[Kind::Str, Kind::Dstr]) && item.loc(Part::Begin).is_some();
    cx.parse(code).is_some_and(|parsed| {
        let list = parsed.root().filter(|root| root.kind() == Kind::Array);
        parsed.comments().is_empty() && list.is_some_and(|list| list.children().all(is_quoted))
    })
}
