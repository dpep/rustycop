//! Regexps that only look for a text: rubocop-performance's `RegexpMetacharacter`, with RuboCop's `LITERAL_REGEX` and
//! `interpret_string_escapes`.

use super::util::{is_space, only, to_string_literal};
use crate::plugin::{CopConfig, Cx, Kind, Node, Part, Value};

/// Where a regexp may hold on to the string's start and end.
pub struct Anchors {
    /// `^` and `$` are taken for `\A` and `\z`: `SafeMultiline` is off.
    allows_lines: bool,
}

impl Anchors {
    pub fn new(config: &CopConfig) -> Self {
        let is_safe = config.get("SafeMultiline").is_none_or(Value::is_truthy);
        Self {
            allows_lines: !is_safe,
        }
    }

    /// `b` of `/\Ab/`. It still has its escapes.
    pub fn text_at_start<'a>(&self, regexp: Node<'a>) -> Option<&'a str> {
        let text = only_text(regexp)?;
        let line = || text.strip_prefix('^').filter(|_| self.allows_lines);
        let text = text.strip_prefix(r"\A").or_else(line)?;
        is_literal(text).then_some(text)
    }

    /// `b` of `/b\z/`
    pub fn text_at_end<'a>(&self, regexp: Node<'a>) -> Option<&'a str> {
        let text = only_text(regexp)?;
        let line = || text.strip_suffix('$').filter(|_| self.allows_lines);
        let text = text.strip_suffix(r"\z").or_else(line)?;
        is_literal(text).then_some(text)
    }
}

/// What is in a regexp on one line, without interpolation and options.
pub fn only_text(regexp: Node<'_>) -> Option<&str> {
    if regexp.kind() != Kind::Regexp {
        return None;
    }
    let mut parts = regexp.children();
    let text = parts.next().filter(|it| it.kind() == Kind::Str)?;
    let options = only(parts).filter(|it| it.kind() == Kind::Regopt)?;
    text.str_value()
        .filter(|_| options.slots().next().is_none())
}

/// `LITERAL_REGEX`, once or more: characters that stand for themselves.
pub fn is_literal(code: &str) -> bool {
    let mut chars = code.chars();
    while let Some(c) = chars.next() {
        let is_literal = match c {
            '\\' => chars
                .next()
                .is_some_and(|c| !"AbBdDgGhHkpPRwWXsSzZ".contains(c) && !c.is_ascii_digit()),
            _ => c.is_ascii_alphanumeric() || is_space(c) || "_-,\"'!#%&<>=;:`~/".contains(c),
        };
        if !is_literal {
            return false;
        }
    }
    !code.is_empty()
}

/// `interpret_string_escapes` for such characters. `None` if they stand for a byte that isn't a character.
pub fn without_escapes(code: &str) -> Option<String> {
    let mut text = String::with_capacity(code.len());
    let mut rest = code;
    while let Some((before, after)) = rest.split_once('\\') {
        text.push_str(before);
        let escaped = after.chars().next()?;
        rest = &after[escaped.len_utf8()..];
        let most = match escaped {
            'x' => 2,
            'u' => 4,
            '\n' => continue,
            _ => {
                text.push(match escaped {
                    'a' => '\x07',
                    'b' => '\x08',
                    'e' => '\x1b',
                    'f' => '\x0c',
                    'n' => '\n',
                    'r' => '\r',
                    's' => ' ',
                    't' => '\t',
                    'v' => '\x0b',
                    other => other,
                });
                continue;
            }
        };
        let count = rest.bytes().take(most).take_while(u8::is_ascii_hexdigit);
        let (digits, after) = rest.split_at(count.count());
        rest = after;
        let code = u32::from_str_radix(digits, 16).ok()?;
        text.push(char::from_u32(code).filter(|_| most == 4 || code < 0x80)?);
    }
    Some(text + rest)
}

/// The string and the regexp's text in `a =~ /b/`, `/b/.match(a)` and the like. `text_of` is asked about both sides.
pub fn matched<'a>(
    call: Node<'a>,
    text_of: impl Fn(Node<'a>) -> Option<&'a str>,
) -> Option<(Node<'a>, &'a str)> {
    if call.kind() == Kind::MatchWithLvasgn {
        return Some((call.place(1)?, text_of(call.place(0)?)?));
    }
    let (receiver, argument) = (call.receiver()?, only(call.arguments())?);
    let name = call.method_name()?;
    if name != "==="
        && let Some(text) = text_of(argument)
    {
        return Some((receiver, text));
    }
    let text = text_of(receiver).filter(|_| call.kind() == Kind::Send && name != "!~")?;
    Some((argument, text))
}

/// The call to `method` of `string` that does the same as `call`, where the regexp has this text. `None` as for
/// `without_escapes`.
pub fn call_with_text(
    call: Node<'_>,
    string: Node<'_>,
    method: &str,
    text: &str,
    cx: &Cx<'_>,
) -> Option<String> {
    let dot = call.loc(Part::Dot).map_or(".", |dot| cx.text(dot));
    let text = to_string_literal(&without_escapes(text)?);
    Some(format!("{}{dot}{method}({text})", string.source()))
}

/// Why `without_escapes` has no answer
pub const NO_TEXT: &str = "a regexp has an escape that isn't a character";
