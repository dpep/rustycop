//! Adapted from RuboCop's `lint/literal_in_interpolation.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::util::{inspect, inspect_symbol, is_space};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Literal, Node, Part, Span, Value};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/LiteralInInterpolation", |_config| {
        Ok(LiteralInInterpolation)
    })
}

struct LiteralInInterpolation;

impl Cop for LiteralInInterpolation {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Dstr, Kind::Xstr, Kind::Dsym, Kind::Regexp])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        for part in node.children().filter(|it| it.kind() == Kind::Begin) {
            let Some(literal) = part.children().last().filter(|it| is_offending(*it, cx)) else {
                continue;
            };
            let value = match value(part, literal, cx) {
                Ok(Some(value)) => value,
                Ok(None) => continue,
                Err(Unprintable) => {
                    cx.hand_over("an integer that takes more than 64 bits");
                    return;
                }
            };
            cx.offense_with_fix(literal, "Literal interpolation detected.", |fixer, cx| {
                if !follows_literal(part, cx) {
                    let is_bytes = matches!(literal.value(), Some(Literal::Bytes(_)));
                    fixer.replace(
                        part,
                        if is_bytes {
                            without_quotes(literal)
                        } else {
                            value
                        },
                    );
                }
            });
        }
    }
}

/// An integer whose digits aren't known here.
struct Unprintable;

fn is_offending(node: Node<'_>, cx: &Cx<'_>) -> bool {
    let is_keyword =
        node.kind() == Kind::Str && node.loc(Part::Begin).is_none() || node.source() == "__LINE__";
    let is_in_regexp = || {
        let around = node.parent().and_then(Node::parent);
        around.is_some_and(|it| it.kind() == Kind::Regexp)
    };
    !is_keyword
        && prints_as_itself(node)
        && !(is_blank_string(node) && ends_heredoc_line(node, cx))
        && !(node.kind() == Kind::Array && is_in_regexp())
}

/// `prints_as_self?`
fn prints_as_itself(node: Node<'_>) -> bool {
    match node.kind() {
        Kind::Irange | Kind::Erange if node.children().count() < 2 => node
            .children()
            .all(|it| it.is_any(&[Kind::Int, Kind::Float])),
        Kind::Array | Kind::Hash | Kind::Pair | Kind::Irange | Kind::Erange => {
            node.children().all(prints_as_itself)
        }
        kind => kind.is_basic_literal(),
    }
}

fn is_blank_string(node: Node<'_>) -> bool {
    node.kind() == Kind::Str
        && node
            .str_value()
            .is_some_and(|it| it.chars().all(char::is_whitespace))
}

/// Spaces there are kept from editors that remove them.
fn ends_heredoc_line(node: Node<'_>, cx: &Cx<'_>) -> bool {
    let Some(part) = node.parent() else {
        return false;
    };
    let is_heredoc = part
        .parent()
        .is_some_and(|it| it.kind() == Kind::Dstr && it.is_heredoc());
    let line = cx.line_text(node.last_line());
    is_heredoc && line.chars().count() as u32 == cx.column(part.span().end)
}

/// `correctable_value`: what to write instead, if that can be done.
fn value(part: Node<'_>, literal: Node<'_>, cx: &Cx<'_>) -> Result<Option<String>, Unprintable> {
    let Some(around) = part.parent() else {
        return Ok(None);
    };
    let mut value = printed(literal, cx)?;
    if around.kind() == Kind::Regexp && around.is_slash_literal() {
        value = escape_slashes(&value);
    }
    let (before, after) = cx.source().text().split_at(part.span().start as usize);
    let following = after[part.source().len()..].chars().next();
    let starts_sequence = |c: Option<char>| matches!(c, Some('{' | '@' | '$'));
    if starts_sequence(value.chars().next().or(following)) && ends_with_hash_sign(before) {
        return Ok(None);
    }
    if starts_sequence(following) && ends_with_hash_sign(&value) {
        value.insert(value.len() - 1, '\\');
    }
    let list = around
        .parent()
        .filter(|it| around.is_any(&[Kind::Dstr, Kind::Dsym]) && it.kind() == Kind::Array)
        .filter(|it| it.is_percent_literal());
    let splits_element = value.is_empty() || value.contains(is_space);
    if list.is_some() && splits_element || breaks_delimiters(list.unwrap_or(around), &value, cx) {
        return Ok(None);
    }
    Ok(Some(value))
}

/// `autocorrected_value`
fn printed(node: Node<'_>, cx: &Cx<'_>) -> Result<String, Unprintable> {
    Ok(match (node.kind(), node.value()) {
        (Kind::Nil, _) => String::new(),
        (Kind::Str, Some(Literal::Str(text))) => escape(text),
        (Kind::Str, _) => without_quotes(node),
        (Kind::Sym, _) => {
            let start = node.loc(Part::Begin).unwrap_or(node.span().at_start()).end;
            let end = node.loc(Part::End).unwrap_or(node.span().at_end()).start;
            cx.text(Span::new(start, end)).replace('"', "\\\"")
        }
        _ => printed_inside(node)?,
    })
}

/// `autocorrected_value_in_hash`
fn printed_inside(node: Node<'_>) -> Result<String, Unprintable> {
    Ok(match (node.kind(), node.value()) {
        (Kind::Int, Some(Literal::Int(number))) => number.to_string(),
        (Kind::Int, _) => big_integer(node.source()).ok_or(Unprintable)?,
        (Kind::Float, Some(Literal::Float(number))) => Value::Float(number).to_string(),
        (Kind::Str, Some(Literal::Str(text))) => escape(&inspect(text)),
        (Kind::Str, _) => return Err(Unprintable),
        (Kind::Sym, _) => escape(&inspect_symbol(node.name().unwrap_or_default())),
        (Kind::Array, _) if node.is_percent_literal() => {
            let element = |it: Node<'_>| inspect(it.name().or(it.str_value()).unwrap_or_default());
            let elements: Vec<String> = node.children().map(element).collect();
            escape(&format!("[{}]", elements.join(", ")))
        }
        (Kind::Array, _) => escape(node.source()),
        (Kind::Hash, _) => {
            let pair = |it: Node<'_>| {
                let (key, value) = (it.key(), it.pair_value());
                let printed = |it: Option<Node<'_>>| it.map_or(Ok(String::new()), printed_inside);
                Ok(format!("{}=>{}", printed(key)?, printed(value)?))
            };
            let pairs: Result<Vec<String>, Unprintable> = node.children().map(pair).collect();
            format!("{{{}}}", pairs?.join(", "))
        }
        _ => node.source().replace('"', "\\\""),
    })
}

/// One that is written with decimal digits.
fn big_integer(code: &str) -> Option<String> {
    let digits = code.replace('_', "");
    let unsigned = digits.trim_start_matches(['-', '+']);
    let is_decimal = !unsigned.starts_with('0') && unsigned.bytes().all(|b| b.is_ascii_digit());
    is_decimal.then(|| digits.trim_start_matches('+').to_owned())
}

fn without_quotes(node: Node<'_>) -> String {
    let code = node.source();
    let code = code.strip_prefix('"').unwrap_or(code);
    code.strip_suffix('"').unwrap_or(code).to_owned()
}

/// `escape_string_content`
fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        let starts_sequence = c == '#' && matches!(chars.peek(), Some('@' | '{' | '$'));
        if matches!(c, '\\' | '"') || starts_sequence {
            escaped.push('\\');
        }
        escaped.push(c);
    }
    escaped
}

/// `handle_special_regexp_chars`
fn escape_slashes(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    let mut parts = text.split('/').peekable();
    while let Some(part) = parts.next() {
        if parts.peek().is_none() {
            escaped.push_str(part);
            break;
        }
        let code = part.trim_end_matches('\\');
        let backslashes = part.len() - code.len();
        escaped.push_str(code);
        escaped.push_str(&"\\".repeat(2 * ((backslashes + 1) / 4) + 1));
        escaped.push('/');
    }
    escaped
}

/// `unescaped_hash_sign?`
fn ends_with_hash_sign(text: &str) -> bool {
    text.strip_suffix('#').is_some_and(|before| {
        let backslashes = before.len() - before.trim_end_matches('\\').len();
        backslashes.is_multiple_of(2)
    })
}

/// `breaks_delimiters?`
fn breaks_delimiters(literal: Node<'_>, value: &str, cx: &Cx<'_>) -> bool {
    let delimiter = |part| literal.loc(part).map(|at| cx.text(at));
    let open = delimiter(Part::Begin).and_then(|it| it.chars().last());
    let close = delimiter(Part::End).and_then(|it| it.chars().next());
    let Some((open, close)) = open.zip(close) else {
        return false;
    };
    if open == close {
        let is_escaped = close == '"'
            || close == '/' && literal.kind() == Kind::Regexp && literal.is_slash_literal();
        return !is_escaped && value.contains(close);
    }
    let mut depth = 0;
    for c in value.chars() {
        depth += i32::from(c == open) - i32::from(c == close);
        if depth < 0 {
            return true;
        }
    }
    depth != 0
}

/// `follows_literal_interpolation?`: the fix there may end with a `#`.
fn follows_literal(part: Node<'_>, cx: &Cx<'_>) -> bool {
    let previous = part.left_sibling().filter(|it| it.kind() == Kind::Begin);
    let literal = previous.and_then(|it| it.children().last());
    let Some((previous, literal)) = previous.zip(literal).filter(|it| is_offending(it.1, cx))
    else {
        return false;
    };
    let value = value(previous, literal, cx).ok().flatten();
    value.is_some_and(|value| value.is_empty() || value.ends_with('#'))
}
