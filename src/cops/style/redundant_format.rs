//! Adapted from RuboCop's `style/redundant_format.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::format_string::{Style, Token, count_sequences};
use crate::cops::support::util::{inspect, interpolated_text, only};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Literal, Node, Part, Value};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/RedundantFormat", |_| Ok(RedundantFormat))
}

struct RedundantFormat;

impl Cop for RedundantFormat {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["format", "sprintf"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let replacement = match only(node.arguments()) {
            Some(value) => only_argument(node, value),
            None => formatted(node),
        };
        match replacement {
            Ok(None) => {}
            Ok(Some(replacement)) => {
                let method = node.method_name().unwrap_or_default();
                let message = format!("Use `{replacement}` directly instead of `{method}`.");
                cx.offense_with_fix(node, message, |fixer, _| fixer.replace(node, replacement));
            }
            Err(reason) => cx.hand_over(reason),
        }
    }
}

/// What to write instead, or why only Ruby can tell
type Replacement = Result<Option<String>, &'static str>;

/// `format_without_additional_args?`
fn only_argument(node: Node<'_>, value: Node<'_>) -> Replacement {
    let is_kernel = |it: Node<'_>| it.is_global_const("Kernel");
    if !node.receiver().is_none_or(is_kernel) {
        return Ok(None);
    }
    let text = match value.kind() {
        Kind::Const => return Ok(Some(escape_control_chars(value.source()))),
        Kind::Str => value.str_value().map(str::to_owned),
        Kind::Dstr => {
            let strings = value.children().filter(|it| it.kind() == Kind::Str);
            strings.map(Node::str_value).collect()
        }
        _ => return Ok(None),
    };
    let text = text.ok_or(NOT_UTF_8)?;
    let is_plain = count_sequences(&text) == 0;
    Ok(is_plain.then(|| escape_control_chars(value.source())))
}

const NOT_UTF_8: &str = "a string that isn't valid UTF-8";

/// `detect_unnecessary_fields`: what the call returns, if all it is given are literals
fn formatted(node: Node<'_>) -> Replacement {
    let mut arguments = node.arguments();
    let template = arguments
        .next()
        .filter(|it| it.kind() == Kind::Str && !it.is_heredoc());
    let Some(template) = template else {
        return Ok(None);
    };
    let text = template.str_value().ok_or(NOT_UTF_8)?;
    let arguments: Vec<Node<'_>> = arguments.collect();
    let splats = |it: &Node<'_>| {
        it.kind() == Kind::Splat
            || it.kind() == Kind::Hash && it.children().any(|it| it.kind() == Kind::Kwsplat)
    };
    if arguments.is_empty() || arguments.iter().any(splats) {
        return Ok(None);
    }
    let tokens = Token::all(text);
    if tokens.is_empty() || tokens.len() != count_sequences(text) {
        return Ok(None);
    }
    let Some(values) = values(&tokens, arguments)? else {
        return Ok(None);
    };
    let (mut result, mut from) = (String::new(), 0);
    for (token, value) in tokens.iter().zip(values) {
        result.push_str(plain(&text[from..token.start])?);
        result.push_str(&field(token, value)?);
        from = token.end;
    }
    result.push_str(plain(&text[from..])?);
    let delimiters = template.loc(Part::Begin).zip(template.loc(Part::End));
    let Some((open, close)) = delimiters else {
        return Err("a string without delimiters");
    };
    let source = |at: crate::plugin::Span| {
        let start = template.span().start;
        &template.source()[(at.start - start) as usize..(at.end - start) as usize]
    };
    let (open, close) = (source(open), source(close));
    let interpolates = node
        .descendants()
        .any(|it| it.is_any(&[Kind::Dstr, Kind::Dsym]));
    let result = escape_control_chars(&result);
    Ok(Some(match open.strip_prefix("%q") {
        Some(delimiter) if interpolates => format!("%Q{delimiter}{result}{close}"),
        None if interpolates && open == "'" => format!("\"{result}\""),
        _ => format!("{open}{result}{close}"),
    }))
}

/// Text between the sequences. Ruby has more to say about a `%` in it.
fn plain(text: &str) -> Result<&str, &'static str> {
    match text.contains('%') {
        true => Err("a `%` that starts no sequence"),
        false => Ok(text),
    }
}

enum Argument<'a> {
    Text(String),
    Int(i64),
    Float(f64),
    /// Of these only Ruby knows the value.
    Other(Node<'a>),
}

/// What each sequence formats. `None` if one of them isn't a literal that fits, or if Ruby
/// would raise an `ArgumentError`.
fn values<'a>(
    tokens: &[Token<'_>],
    arguments: Vec<Node<'a>>,
) -> Result<Option<Vec<Argument<'a>>>, &'static str> {
    let all = arguments.clone();
    let mut rest = arguments.into_iter();
    let (mut values, mut numbered) = (Vec::new(), 0);
    for token in tokens {
        let hash = rest.as_slice().iter().find(|it| it.kind() == Kind::Hash);
        let argument = if token.width.starts_with('*') {
            return Err("a width that is an argument");
        } else if let (Some(name), Some(hash)) = (token.name, hash) {
            let pairs = hash.each_node().filter(|it| it.kind() == Kind::Pair);
            let mut pairs = pairs.filter(|it| is_symbol(it.key(), name));
            pairs.next().and_then(Node::pair_value)
        } else if let Some(number) = argument_number(token)? {
            numbered += 1;
            rest.as_slice().get(number.wrapping_sub(1)).copied()
        } else {
            rest.next()
        };
        let Some(argument) = argument.filter(|it| fits(token, *it)) else {
            return Ok(None);
        };
        let Some(value) = value(token, argument)? else {
            return Ok(None);
        };
        values.push(value);
    }
    let named = tokens.iter().filter(|it| it.style != Style::Unannotated);
    let named = named.count();
    if named > 0 {
        let hash = all
            .first()
            .filter(|it| all.len() == 1 && it.kind() == Kind::Hash);
        let Some(hash) = hash.filter(|_| named == tokens.len()) else {
            return Ok(None);
        };
        // Ruby takes the last of several, and doesn't look in hashes inside.
        let is_once = |token: &Token<'_>| {
            let name = token.name.unwrap_or_default();
            let count = |keys: &mut dyn Iterator<Item = Option<Node<'_>>>| {
                keys.filter(|key| is_symbol(*key, name)).count()
            };
            count(&mut hash.pairs().map(Node::key)) == 1
                && count(&mut hash.each_node().map(Node::key)) == 1
        };
        if !tokens.iter().all(is_once) {
            return Err("a name that isn't there once");
        }
    }
    let is_mixed = numbered > 0 && numbered < tokens.len();
    let has_valued_keys = all.iter().flat_map(|it| it.pairs()).filter_map(Node::key);
    let mut keys = has_valued_keys.filter(|it| it.value().is_none());
    if keys.next().is_some() {
        return Err("a key whose value only Ruby knows");
    }
    Ok((!is_mixed).then_some(values))
}

fn is_symbol(key: Option<Node<'_>>, name: &str) -> bool {
    key.is_some_and(|key| key.kind() == Kind::Sym && key.name() == Some(name))
}

/// The 1 of `%1$s`
fn argument_number(token: &Token<'_>) -> Result<Option<usize>, &'static str> {
    let Some((before, after)) = token.flags.split_once('$') else {
        return Ok(None);
    };
    let digits = before.trim_start_matches(|c: char| !c.is_ascii_digit());
    match digits.parse() {
        Ok(number) if !after.contains('$') && number > 0 => Ok(Some(number)),
        _ => Err("an argument with more than one number"),
    }
}

/// `matching_argument?`, but for the value of a number
fn fits(token: &Token<'_>, argument: Node<'_>) -> bool {
    use Kind::*;
    let is_number = argument.is_any(&[Int, Float, Rational, Complex]);
    let is_text = argument.is_any(&[Str, Dstr, Sym, Dsym, True, False, Nil]);
    let is_sized = !token.width.is_empty() || token.text.contains('.');
    let fits = match token.kind {
        None | Some("s") => is_number || is_text,
        Some("d" | "i" | "u" | "f") => is_number || argument.kind() == Str || is_ratio(argument),
        _ => false,
    };
    fits && !(is_sized && argument.kind() == Dstr)
}

/// `1/2r`, `(1/2r)` or the same with a complex number
fn is_ratio(node: Node<'_>) -> bool {
    let inside = match node.kind() {
        Kind::Begin => only(node.children()),
        _ => Some(node),
    };
    inside.is_some_and(|it| {
        let has =
            |place: Option<Node<'_>>, kinds: &[Kind]| place.is_some_and(|it| it.is_any(kinds));
        let other = only(it.arguments());
        it.is_any(&[Kind::Rational, Kind::Complex])
            || it.kind() == Kind::Send
                && has(it.receiver(), &[Kind::Int])
                && (it.is_method("/") && has(other, &[Kind::Rational])
                    || it.is_method("+") && has(other, &[Kind::Complex]))
    })
}

/// `argument_value`. `None` if it isn't the number that is asked for.
fn value<'a>(token: &Token<'_>, node: Node<'a>) -> Result<Option<Argument<'a>>, &'static str> {
    let wants_number = !matches!(token.kind, None | Some("s"));
    Ok(Some(match (node.kind(), node.value()) {
        (Kind::Str, Some(Literal::Str(text))) if wants_number => {
            if !text.bytes().any(|byte| byte.is_ascii_digit()) {
                return Ok(None);
            }
            match number_in(text) {
                Some(Argument::Float(_)) if token.kind != Some("f") => return Ok(None),
                number => number.unwrap_or(Argument::Other(node)),
            }
        }
        (_, Some(Literal::Str(text))) => Argument::Text(text.to_owned()),
        (_, Some(Literal::Int(number))) => Argument::Int(number),
        (_, Some(Literal::Float(number))) => Argument::Float(number),
        (Kind::Nil, _) => Argument::Text(String::new()),
        (Kind::True | Kind::False, _) => Argument::Text(node.source().to_owned()),
        (Kind::Dstr, _) => Argument::Text(interpolated_text(node).ok_or(NOT_UTF_8)?),
        (Kind::Dsym, _) => {
            let first = node.first_child().map(Node::source);
            Argument::Text(first.unwrap_or_default().to_owned())
        }
        _ => Argument::Other(node),
    }))
}

/// A number that is written in the plainest way. Ruby reads others too, such as `0x1f`.
fn number_in<'a>(text: &str) -> Option<Argument<'a>> {
    let digits = text.strip_prefix('-').unwrap_or(text);
    let (whole, fraction) = digits.split_once('.').unwrap_or((digits, "0"));
    let is_number = |it: &str| !it.is_empty() && it.bytes().all(|byte| byte.is_ascii_digit());
    if !is_number(whole) || !is_number(fraction) || whole.len() > 1 && whole.starts_with('0') {
        return None;
    }
    match digits.contains('.') {
        true => text.parse().ok().map(Argument::Float),
        false => text.parse().ok().map(Argument::Int),
    }
}

/// One sequence with its value, as Ruby's `format` writes it
fn field(token: &Token<'_>, value: Argument<'_>) -> Result<String, &'static str> {
    const ONLY_RUBY: &str = "a number that only Ruby can format";
    let size = |text: &str| match text {
        "" => Ok(None),
        _ => text
            .parse::<usize>()
            .map(Some)
            .map_err(|_| "a width that isn't a number"),
    };
    let (width, mut precision) = (size(token.width)?, size(token.precision)?);
    if token.text.contains('.') {
        precision = precision.or(Some(0));
    }
    if width.max(precision).is_some_and(|it| it > 1000) {
        return Err("a large width or precision");
    }
    let (sign, body) = match (token.kind, value) {
        (None | Some("s"), value) => {
            let text = match value {
                Argument::Text(text) => text,
                Argument::Int(number) => number.to_string(),
                Argument::Float(number) => Value::Float(number).inspect(),
                Argument::Other(_) => return Err(ONLY_RUBY),
            };
            let size = precision.unwrap_or(usize::MAX);
            (String::new(), text.chars().take(size).collect::<String>())
        }
        (Some("f"), value) => {
            let digits = precision.unwrap_or(6);
            let text = match value {
                Argument::Int(number) if digits == 0 => number.to_string(),
                Argument::Int(number) => format!("{number}.{}", "0".repeat(digits)),
                Argument::Float(number) if number.is_finite() => format!("{number:.digits$}"),
                _ => return Err(ONLY_RUBY),
            };
            signed(token, &text)
        }
        (_, value @ (Argument::Int(_) | Argument::Float(_))) => {
            let number = match value {
                Argument::Float(number) if number.abs() < 1e15 => number.trunc() as i64,
                Argument::Int(number) => number,
                _ => return Err(ONLY_RUBY),
            };
            let (sign, mut digits) = signed(token, &number.to_string());
            if number == 0 && precision == Some(0) {
                digits.clear();
            }
            let zeros = precision.unwrap_or(0).saturating_sub(digits.len());
            (sign, "0".repeat(zeros) + &digits)
        }
        _ => return Err(ONLY_RUBY),
    };
    let is_number = !matches!(token.kind, None | Some("s"));
    if is_number && token.flags.contains('#') {
        return Err(ONLY_RUBY);
    }
    let length = sign.chars().count() + body.chars().count();
    let missing = width.unwrap_or(0).saturating_sub(length);
    // Neither the number of the argument nor `10` has the flag.
    let number = token.flags.split_once('$').map_or("", |(before, _)| before);
    let number = number.trim_start_matches(|c: char| !matches!(c, '1'..='9'));
    let has_zero = token.flags.replacen(number, "", 1).contains('0');
    let pads_zeros = is_number && has_zero && (token.kind == Some("f") || precision.is_none());
    Ok(if token.flags.contains('-') {
        format!("{sign}{body}{}", " ".repeat(missing))
    } else if pads_zeros {
        format!("{sign}{}{body}", "0".repeat(missing))
    } else {
        format!("{}{sign}{body}", " ".repeat(missing))
    })
}

/// A number's sign, which `+` and a space ask for, and the rest
fn signed(token: &Token<'_>, number: &str) -> (String, String) {
    let (sign, digits) = match number.strip_prefix('-') {
        Some(digits) => ("-", digits),
        None if token.flags.contains('+') => ("+", number),
        None if token.flags.contains(' ') => (" ", number),
        None => ("", number),
    };
    (sign.to_owned(), digits.to_owned())
}

/// As `String#dump` has them
fn escape_control_chars(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\u{80}'..='\u{9f}' => escaped.push_str(&format!("\\u{:04X}", u32::from(c))),
            '\n' | '\t' | '\r' | '\x07'..='\x0c' | '\x1b' => {
                let inspected = inspect(c.encode_utf8(&mut [0; 4]));
                escaped.push_str(&inspected[1..inspected.len() - 1]);
            }
            _ if c.is_control() => escaped.push_str(&format!("\\x{:02X}", u32::from(c))),
            _ => escaped.push(c),
        }
    }
    escaped
}
