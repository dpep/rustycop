//! Adapted from RuboCop's `style/string_concatenation.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::util::inspect;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Literal, Node, NodeId, Part};
use std::collections::HashSet;

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/StringConcatenation", |config| {
        let mode = config.get("Mode").map(ToString::to_string);
        Ok(StringConcatenation {
            is_conservative: mode.as_deref() == Some("conservative"),
        })
    })
}

struct StringConcatenation {
    /// Only what starts with a string.
    is_conservative: bool,
}

#[derive(Default)]
struct Corrected(HashSet<NodeId>);

impl Cop for StringConcatenation {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["+"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let (Some(left), Some(right)) = (node.receiver(), node.first_argument()) else {
            return;
        };
        let is_string = |it: Node<'_>| it.kind() == Kind::Str;
        if !(is_string(left) || is_string(right)) || right.right_sibling().is_some() {
            return;
        }
        if is_string(left) && is_string(right) && is_split_after_operator(node) {
            return;
        }
        let parents = node.ancestors().take_while(|parent| is_plus(*parent));
        let topmost = parents.last().unwrap_or(node);
        if topmost.heredocs().next().is_some() {
            return;
        }
        let mut parts = Vec::new();
        collect_parts(topmost, &mut parts);
        if self.is_conservative && !parts.first().copied().is_some_and(is_string) {
            return;
        }
        let message = "Prefer string interpolation to string concatenation.";
        cx.offense_with_fix(topmost, message, |fixer, cx| {
            let corrected = &mut cx.state::<Corrected>().0;
            let is_inside = topmost.ancestors().any(|it| corrected.contains(&it.id()));
            if is_inside || parts.iter().copied().any(is_uncorrectable) {
                return;
            }
            corrected.insert(topmost.id());
            fixer.replace(topmost, interpolated(&parts));
        });
    }
}

/// `line_end_concatenation?`, for `Style/LineEndConcatenation`.
fn is_split_after_operator(node: Node<'_>) -> bool {
    let source = node.source();
    source.contains('\n')
        && source.match_indices('+').any(|(at, _)| {
            let after = source[at + 1..].trim_start_matches([' ', '\t', '\r', '\x0b', '\x0c']);
            after.starts_with('\n')
        })
}

fn is_plus(node: Node<'_>) -> bool {
    node.kind() == Kind::Send && node.is_method("+")
}

fn collect_parts<'a>(node: Node<'a>, parts: &mut Vec<Node<'a>>) {
    if !is_plus(node) {
        parts.push(node);
        return;
    }
    for part in [node.receiver(), node.first_argument()]
        .into_iter()
        .flatten()
    {
        collect_parts(part, parts);
    }
}

fn is_uncorrectable(part: Node<'_>) -> bool {
    part.is_multiline() || part.descendants().any(|it| it.kind().is_any_block())
}

fn interpolated(parts: &[Node<'_>]) -> String {
    let mut text = String::from("\"");
    for part in parts {
        let mut part = adjusted(*part);
        if part == "\"" {
            part = "\\\"".into();
        }
        // `#` before `{` must not become an interpolation.
        if part.starts_with(['{', '@', '$']) && ends_with_bare_hash(&text[1..]) {
            text.insert(text.len() - 1, '\\');
        }
        text.push_str(&part);
    }
    text + "\""
}

fn ends_with_bare_hash(text: &str) -> bool {
    let before = text.strip_suffix('#');
    before.is_some_and(|before| {
        let backslashes = before.len() - before.trim_end_matches('\\').len();
        backslashes % 2 == 0
    })
}

/// `adjust_str`
fn adjusted(part: Node<'_>) -> String {
    match part.kind() {
        Kind::Str => adjusted_literal(part),
        Kind::Dstr | Kind::Begin => part.children().map(adjusted).collect(),
        _ => format!("#{{{}}}", part.source()),
    }
}

fn adjusted_literal(part: Node<'_>) -> String {
    let source = part.source();
    let is_in_dstr = part
        .parent()
        .is_some_and(|parent| parent.kind() == Kind::Dstr);
    if source == "__FILE__" && !is_in_dstr {
        return format!("#{{{source}}}");
    }
    match part.loc(Part::Begin) {
        Some(_) if source.starts_with('\'') => escaped(part.str_value().unwrap_or_default()),
        Some(_) if source.starts_with('"') => source[1..source.len() - 1].to_owned(),
        _ => match part.value() {
            Some(Literal::Str(text)) => inspected(text),
            Some(Literal::Bytes(bytes)) => inspected_bytes(bytes),
            _ => String::new(),
        },
    }
}

fn inspected(text: &str) -> String {
    let quoted = inspect(text);
    quoted[1..quoted.len() - 1].to_owned()
}

/// Of a string that isn't UTF-8.
fn inspected_bytes(bytes: &[u8]) -> String {
    let mut text = String::new();
    for chunk in bytes.utf8_chunks() {
        text += &inspected(chunk.valid());
        text.extend(chunk.invalid().iter().map(|byte| format!("\\x{byte:02X}")));
    }
    text
}

/// The value as it is between double quotes.
fn escaped(value: &str) -> String {
    let mut text = String::with_capacity(value.len());
    for (at, c) in value.char_indices() {
        let interpolates = || value[at + 1..].starts_with(['{', '@', '$']);
        if matches!(c, '\\' | '"') || c == '#' && interpolates() {
            text.push('\\');
        }
        text.push(c);
    }
    text
}
