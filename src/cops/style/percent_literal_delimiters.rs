use crate::plugin::{ConfigError, Cop, CopDef, Cx, Interests, Kind, Node, Part, Span, Value};
use std::collections::HashMap;

const TYPES: [&str; 10] = ["%", "%i", "%I", "%q", "%Q", "%r", "%s", "%w", "%W", "%x"];

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/PercentLiteralDelimiters", |config| {
        let mut preferred = HashMap::new();
        if let Some(Value::Map(options)) = config.get("PreferredDelimiters") {
            let invalid = options.iter().map(|(key, _)| key);
            let invalid: Vec<&str> = invalid
                .filter(|key| *key != "default" && !TYPES.contains(key))
                .collect();
            if !invalid.is_empty() {
                return Err(ConfigError(format!(
                    "Invalid preferred delimiter config key: {}",
                    invalid.join(", ")
                )));
            }
            let delimiters = |key| {
                let mut chars = options.get(key)?.as_str()?.chars();
                Some((chars.next()?, chars.next()?))
            };
            for name in TYPES {
                if let Some(pair) = delimiters(name).or_else(|| delimiters("default")) {
                    preferred.insert(name, pair);
                }
            }
        }
        Ok(PercentLiteralDelimiters { preferred })
    })
}

struct PercentLiteralDelimiters {
    preferred: HashMap<&'static str, (char, char)>,
}

impl Cop for PercentLiteralDelimiters {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[
            Kind::Array,
            Kind::Regexp,
            Kind::Str,
            Kind::Dstr,
            Kind::Sym,
            Kind::Xstr,
        ])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if !node.source().starts_with('%') {
            return;
        }
        let (Some(begin), Some(end)) = (node.loc(Part::Begin), node.loc(Part::End)) else {
            return;
        };
        let mut name = cx.text(begin).chars();
        let used = name.next_back();
        let (Some(used), name) = (used, name.as_str()) else {
            return;
        };
        let is_checked = match node.kind() {
            Kind::Array => matches!(name, "%w" | "%W" | "%i" | "%I"),
            Kind::Regexp => name == "%r",
            Kind::Sym => name == "%s",
            Kind::Xstr => name == "%x",
            _ => matches!(name, "%" | "%Q" | "%q"),
        };
        let Some(&(open, close)) = self.preferred.get(name).filter(|_| is_checked) else {
            return;
        };
        if used == open
            || contains(node, [open, close])
            || has_its_delimiters(
                node,
                name,
                pair_of(used),
                cx.text(Span::new(begin.end, end.start)),
            )
        {
            return;
        }
        let message = format!("`{name}`-literals should be delimited by `{open}` and `{close}`.");
        cx.offense_with_fix(node, message, |fixer, _| {
            fixer.replace(begin, format!("{name}{open}"));
            fixer.replace(end, close);
        });
    }
}

/// `include_same_character_as_used_for_delimiter?`
fn has_its_delimiters(node: Node<'_>, name: &str, used: [char; 2], inside: &str) -> bool {
    match name {
        "%w" | "%i" => contains(node, used),
        "%q" | "%s" | "%r" => {
            let mut chars = inside.chars();
            while let Some(c) = chars.next() {
                if c == '\\' && chars.next().is_some_and(|escaped| used.contains(&escaped)) {
                    return true;
                }
            }
            false
        }
        _ => false,
    }
}

/// One of the delimiters is in the literal, other than in an interpolation.
fn contains(node: Node<'_>, delimiters: [char; 2]) -> bool {
    match (node.kind(), node.str_value().or(node.name())) {
        (Kind::Str | Kind::Sym, Some(text)) => text.contains(delimiters),
        _ => node
            .children()
            .filter(|child| matches!(child.kind(), Kind::Str | Kind::Sym))
            .any(|child| child.source().contains(delimiters)),
    }
}

fn pair_of(delimiter: char) -> [char; 2] {
    match delimiter {
        '(' => ['(', ')'],
        '[' => ['[', ']'],
        '{' => ['{', '}'],
        '<' => ['<', '>'],
        other => [other, other],
    }
}
