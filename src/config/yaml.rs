//! YAML 1.1 as Psych reads and writes it. `libyaml-safer` is a port of the C
//! library Psych uses, so scanning, folding and quoting are the same; typing
//! plain scalars is Psych's own, ported here from `ScalarScanner`; see NOTICE.md.

use super::regexp::{RubyRegex, split_literal};
use super::value::{Map, Value, float_to_s};
use libyaml_safer::{
    Emitter, Encoding, Event, EventData, MappingStyle, Parser, ScalarStyle, SequenceStyle,
};
use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Debug)]
pub(crate) struct Document {
    pub(crate) root: Value,
    /// Key, the line it is first on, and the line that overrides it.
    pub(crate) duplicates: Vec<(String, u64, u64)>,
}

/// The first document of `text`. The rest is still checked for syntax.
pub(crate) fn parse(text: &str) -> Result<Document, String> {
    let mut input = text.as_bytes();
    let mut parser = Parser::new();
    parser.set_input_string(&mut input);
    let mut reader = Reader {
        parser,
        anchors: HashMap::new(),
        duplicates: Vec::new(),
        depth: 0,
        aliased: 0,
    };
    let mut root = None;
    loop {
        match reader.next()?.data {
            EventData::StreamEnd => break,
            EventData::DocumentStart { .. } => {
                let event = reader.next()?;
                let duplicates = reader.duplicates.len();
                let value = reader.value(event)?.value;
                if root.is_none() {
                    root = Some(value);
                } else {
                    reader.duplicates.truncate(duplicates);
                }
            }
            _ => {}
        }
    }
    Ok(Document {
        root: root.unwrap_or(Value::Null),
        duplicates: reader.duplicates,
    })
}

/// Where a key is written, and the keys of its mapping.
#[derive(Clone, Debug, Default)]
pub(crate) struct Lines {
    pub(crate) line: u64,
    pub(crate) keys: HashMap<String, Lines>,
}

/// The lines that the keys of the first document are on. Nothing for text that
/// `parse` rejects.
pub(crate) fn lines(text: &str) -> Lines {
    let mut input = text.as_bytes();
    let mut parser = Parser::new();
    parser.set_input_string(&mut input);
    let mut anchors = HashMap::new();
    while let Ok(event) = parser.parse() {
        match event.data {
            EventData::StreamStart { .. } | EventData::DocumentStart { .. } => {}
            _ => return lines_of(event, &mut parser, &mut anchors).unwrap_or_default(),
        }
    }
    Lines::default()
}

fn lines_of(
    event: Event,
    parser: &mut Parser<&mut &[u8]>,
    anchors: &mut HashMap<String, Lines>,
) -> Option<Lines> {
    let mut found = Lines {
        line: event.start_mark.line + 1,
        keys: HashMap::new(),
    };
    let anchor = match event.data {
        EventData::Alias { anchor } => return anchors.get(&anchor).cloned(),
        EventData::Scalar { anchor, .. } => anchor,
        EventData::SequenceStart { anchor, .. } => {
            loop {
                let event = parser.parse().ok()?;
                if event.data == EventData::SequenceEnd {
                    break;
                }
                // For `<<: [*a, *b]`, where the first one wins.
                for (key, lines) in lines_of(event, parser, anchors)?.keys {
                    found.keys.entry(key).or_insert(lines);
                }
            }
            anchor
        }
        EventData::MappingStart { anchor, .. } => {
            loop {
                let event = parser.parse().ok()?;
                let line = event.start_mark.line + 1;
                let key = match &event.data {
                    EventData::MappingEnd => break,
                    EventData::Scalar { value, .. } => value.clone(),
                    _ => String::new(),
                };
                lines_of(event, parser, anchors)?;
                let event = parser.parse().ok()?;
                let value = lines_of(event, parser, anchors)?;
                if key == "<<" {
                    found.keys.extend(value.keys);
                } else {
                    found.keys.insert(key, Lines { line, ..value });
                }
            }
            anchor
        }
        _ => None,
    };
    if let Some(anchor) = anchor {
        anchors.insert(anchor, found.clone());
    }
    Some(found)
}

struct Reader<'r, 'b> {
    parser: Parser<&'r mut &'b [u8]>,
    anchors: HashMap<String, Value>,
    duplicates: Vec<(String, u64, u64)>,
    depth: usize,
    /// How many values aliases have stood for.
    aliased: usize,
}

/// Far more than any config has. A few aliases of aliases can stand for more values than
/// memory holds, and deep nesting overflows the stack.
const MAX_ALIASED: usize = 1_000_000;
const MAX_DEPTH: usize = 200;

/// Of a value and all those in it.
fn size(value: &Value) -> usize {
    1 + match value {
        Value::List(values) => values.iter().map(size).sum(),
        Value::Map(map) => map.iter().map(|(_, value)| size(value)).sum(),
        _ => 0,
    }
}

struct Node {
    value: Value,
    /// A scalar's text, which duplicate keys are compared by.
    text: Option<String>,
    line: u64,
    kind: NodeKind,
}

#[derive(PartialEq)]
enum NodeKind {
    Collection,
    Scalar,
}

impl Reader<'_, '_> {
    fn next(&mut self) -> Result<Event, String> {
        self.parser.parse().map_err(|e| {
            let at = e.problem_mark().unwrap_or_default();
            let context = e.context().map_or(String::new(), |c| format!("{c} "));
            format!(
                "{context}{} at line {} column {}",
                e.problem(),
                at.line + 1,
                at.column + 1
            )
        })
    }

    fn value(&mut self, event: Event) -> Result<Node, String> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(format!("more than {MAX_DEPTH} levels of nesting"));
        }
        let node = self.value_here(event);
        self.depth -= 1;
        node
    }

    fn value_here(&mut self, event: Event) -> Result<Node, String> {
        let line = event.start_mark.line + 1;
        let collection = |value| Node {
            value,
            text: None,
            line,
            kind: NodeKind::Collection,
        };
        match event.data {
            EventData::Alias { anchor } => {
                let value = self.anchors.get(&anchor);
                let value =
                    value.ok_or(format!("An alias referenced an unknown anchor: {anchor}"))?;
                self.aliased += size(value);
                if self.aliased > MAX_ALIASED {
                    return Err(format!("aliases for more than {MAX_ALIASED} values"));
                }
                Ok(collection(value.clone()))
            }
            EventData::Scalar {
                anchor,
                tag,
                value: text,
                quoted_implicit,
                ..
            } => {
                let value = scalar(&text, tag.as_deref(), quoted_implicit)?;
                self.remember(anchor, &value);
                Ok(Node {
                    value,
                    text: Some(text),
                    line,
                    kind: NodeKind::Scalar,
                })
            }
            EventData::SequenceStart { anchor, .. } => {
                let mut list = Vec::new();
                loop {
                    let event = self.next()?;
                    if event.data == EventData::SequenceEnd {
                        break;
                    }
                    list.push(self.value(event)?.value);
                }
                let value = Value::List(list);
                self.remember(anchor, &value);
                Ok(collection(value))
            }
            EventData::MappingStart { anchor, .. } => {
                let value = Value::Map(self.mapping()?);
                self.remember(anchor, &value);
                Ok(collection(value))
            }
            other => Err(format!("unexpected YAML event {other:?}")),
        }
    }

    fn remember(&mut self, anchor: Option<String>, value: &Value) {
        if let Some(anchor) = anchor {
            self.anchors.insert(anchor, value.clone());
        }
    }

    fn mapping(&mut self) -> Result<Map, String> {
        let mut map = Map::new();
        let mut lines: HashMap<String, u64> = HashMap::new();
        let mut duplicates = Vec::new();
        loop {
            let event = self.next()?;
            if event.data == EventData::MappingEnd {
                break;
            }
            let key = self.value(event)?;
            let event = self.next()?;
            let node = self.value(event)?;
            if let Some(text) = key.text
                && let Some(first) = lines.insert(text.clone(), key.line)
            {
                duplicates.push((text, first, key.line));
            }
            let name = match key.value {
                Value::Symbol(name) => format!(":{name}"),
                other => other.to_string(),
            };
            match (name.as_str(), node.value) {
                ("<<", Value::Map(base)) if node.kind == NodeKind::Collection => {
                    for (key, value) in base {
                        map.insert(key, value);
                    }
                }
                ("<<", Value::List(bases)) if bases.iter().all(|b| b.as_map().is_some()) => {
                    let mut merged = Map::new();
                    for base in bases.into_iter().rev() {
                        let Value::Map(base) = base else { continue };
                        for (key, value) in base {
                            merged.insert(key, value);
                        }
                    }
                    for (key, value) in merged {
                        map.insert(key, value);
                    }
                }
                (_, value) => {
                    map.insert(name, value);
                }
            }
        }
        self.duplicates.extend(duplicates);
        Ok(map)
    }
}

fn scalar(text: &str, tag: Option<&str>, quoted: bool) -> Result<Value, String> {
    if quoted {
        return Ok(Value::Str(text.into()));
    }
    let Some(tag) = tag else {
        return tokenize(text);
    };
    Ok(match tag {
        "!str" | "!ruby/string" | "tag:yaml.org,2002:str" => Value::Str(text.into()),
        "!ruby/regexp" => {
            let literal = split_literal(text)
                .filter(|(_, flags)| flags.chars().all(|f| "mixn".contains(f)))
                .map_or_else(|| "//".to_string(), |_| text.to_string());
            RubyRegex::from_literal(&literal)?;
            Value::Regexp(literal)
        }
        "!float" | "tag:yaml.org,2002:float" => Value::Float(tokenize(text)?.to_f()),
        tag if tag.starts_with("!ruby/sym") => Value::Symbol(text.into()),
        tag if tag.starts_with("!ruby/") => {
            return Err(format!("Tried to load unspecified class: {tag}"));
        }
        _ => tokenize(text)?,
    })
}

/// A plain scalar with Psych's implicit type.
fn tokenize(text: &str) -> Result<Value, String> {
    if text.is_empty() {
        return Ok(Value::Null);
    }
    let string = || Ok(Value::Str(text.into()));
    if starts_like_a_word(text) || text.contains('\n') {
        if text.chars().count() > 5 {
            return string();
        }
        return Ok(match text.to_ascii_lowercase().as_str() {
            "~" | "null" => Value::Null,
            "yes" | "true" | "on" => Value::Bool(true),
            "no" | "false" | "off" => Value::Bool(false),
            _ => Value::Str(text.into()),
        });
    }
    if !text.starts_with('0')
        && let Ok(number) = text.parse::<i64>()
    {
        return Ok(Value::Int(number));
    }

    let patterns = patterns();
    if patterns.time.is_match(text) {
        return Err("Tried to load unspecified class: Time".into());
    }
    if patterns.date.is_match(text) {
        return Err("Tried to load unspecified class: Date".into());
    }
    match text.to_ascii_lowercase().as_str() {
        ".inf" | "+.inf" => return Ok(Value::Float(f64::INFINITY)),
        "-.inf" => return Ok(Value::Float(f64::NEG_INFINITY)),
        ".nan" => return Ok(Value::Float(f64::NAN)),
        _ => {}
    }
    if let Some(name) = text.strip_prefix(':').filter(|name| !name.is_empty()) {
        let quote = name.chars().next().filter(|c| matches!(c, '"' | '\''));
        let inner = quote.and_then(|q| name[1..].rfind(q).map(|end| &name[1..=end]));
        let name = inner.map_or(name, |inner| inner.strip_prefix(':').unwrap_or(inner));
        return Ok(Value::Symbol(name.into()));
    }
    if patterns.sexagesimal.is_match(text) {
        let parts = text.split(':').enumerate();
        let float = text.contains('.');
        let total: f64 = parts
            .map(|(i, part)| {
                let digits = part.replace('_', "");
                digits.parse::<f64>().unwrap_or(0.0) * 60f64.powi((i as i32 - 2).abs())
            })
            .sum();
        return Ok(if float {
            Value::Float(total)
        } else {
            Value::Int(total as i64)
        });
    }
    let digits = text.replace([',', '_'], "");
    if patterns.float.is_match(text) {
        if matches!(text, "." | "+." | "-.") {
            return string();
        }
        return Ok(digits.parse().map_or(Value::Str(text.into()), Value::Float));
    }
    if patterns.integer.is_match(text) {
        return Ok(ruby_integer(&digits).map_or(Value::Str(text.into()), Value::Int));
    }
    string()
}

/// `/^[^\d.:-]?[[:alpha:]_\s!@#$%\^&*(){}<>|\/\\~;=]+/`
fn starts_like_a_word(text: &str) -> bool {
    let wordy = |c: char| {
        c.is_alphabetic() || c.is_ascii_whitespace() || "_!@#$%^&*(){}<>|/\\~;=".contains(c)
    };
    let mut chars = text.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    wordy(first)
        || (!first.is_ascii_digit() && !".:-".contains(first) && chars.next().is_some_and(wordy))
}

struct Patterns {
    time: RubyRegex,
    date: RubyRegex,
    sexagesimal: RubyRegex,
    float: RubyRegex,
    integer: RubyRegex,
}

fn patterns() -> &'static Patterns {
    static PATTERNS: OnceLock<Patterns> = OnceLock::new();
    PATTERNS.get_or_init(|| {
        let re = |source| RubyRegex::new(source).expect("a constant pattern");
        Patterns {
            time: re(
                r"^-?\d{4}-\d{1,2}-\d{1,2}(?:[Tt]|\s+)\d{1,2}:\d\d:\d\d(?:\.\d*)?(?:\s*(?:Z|[-+]\d{1,2}:?(?:\d\d)?))?$",
            ),
            date: re(r"^\d{4}-(?:1[012]|0\d|\d)-(?:[12]\d|3[01]|0\d|\d)$"),
            sexagesimal: re(r"^[-+]?[0-9][0-9_]*(:[0-5]?[0-9]){1,2}(\.[0-9_]*)?$"),
            float: re(r"^(?:[-+]?([0-9][0-9_,]*)?\.[0-9]*([eE][-+][0-9]+)?)$"),
            integer: re(
                r"^(?:[-+]?0b[_,]*[0-1][0-1_,]*|[-+]?0[_,]*[0-7][0-7_,]*|[-+]?(?:0|[1-9](?:[0-9]|,[0-9]|_[0-9])*)|[-+]?0x[_,]*[0-9a-fA-F][0-9a-fA-F_,]*)$",
            ),
        }
    })
}

/// `Integer(text)`: `0x`, `0b` and a leading `0` set the base.
fn ruby_integer(text: &str) -> Option<i64> {
    let (negative, digits) = match text.strip_prefix(['-', '+']) {
        Some(rest) => (text.starts_with('-'), rest),
        None => (false, text),
    };
    let value = if let Some(hex) = digits.strip_prefix("0x") {
        i64::from_str_radix(hex, 16)
    } else if let Some(binary) = digits.strip_prefix("0b") {
        i64::from_str_radix(binary, 2)
    } else if digits.len() > 1 && digits.starts_with('0') {
        i64::from_str_radix(digits, 8)
    } else {
        digits.parse()
    };
    value.ok().map(|v| if negative { -v } else { v })
}

/// `value.to_yaml` without the `---` line.
pub(crate) fn emit(map: &Map) -> String {
    let mut out = Vec::new();
    let mut emitter = Emitter::new();
    emitter.set_output_string(&mut out);
    emitter.set_unicode(true);
    let mut events = vec![
        Event::stream_start(Encoding::Utf8),
        Event::document_start(None, &[], false),
    ];
    emit_map(map, &mut events);
    events.push(Event::document_end(true));
    events.push(Event::stream_end());
    for event in events {
        if emitter.emit(event).is_err() {
            break;
        }
    }
    drop(emitter);
    let text = String::from_utf8(out).unwrap_or_default();
    let body = text.strip_prefix("---").unwrap_or(&text);
    body.trim_start_matches([' ', '\n']).into()
}

fn plain(text: &str) -> Event {
    Event::scalar(None, None, text, true, false, ScalarStyle::Any)
}

fn emit_map(map: &Map, events: &mut Vec<Event>) {
    events.push(Event::mapping_start(None, None, true, MappingStyle::Block));
    for (key, value) in map.iter() {
        match key.strip_prefix(':') {
            Some(_) => events.push(plain(key)),
            None => emit_str(key, events),
        }
        emit_value(value, events);
    }
    events.push(Event::mapping_end());
}

fn emit_value(value: &Value, events: &mut Vec<Event>) {
    match value {
        Value::Null => events.push(plain("")),
        Value::Bool(b) => events.push(plain(&b.to_string())),
        Value::Int(i) => events.push(plain(&i.to_string())),
        Value::Float(x) if x.is_nan() => events.push(plain(".nan")),
        Value::Float(x) if x.is_infinite() => {
            events.push(plain(if *x > 0.0 { ".inf" } else { "-.inf" }));
        }
        Value::Float(x) => events.push(plain(&float_to_s(*x))),
        Value::Str(s) => emit_str(s, events),
        Value::Symbol(s) => events.push(plain(&format!(":{s}"))),
        Value::Regexp(s) => events.push(Event::scalar(
            None,
            Some("!ruby/regexp"),
            s,
            false,
            false,
            ScalarStyle::Any,
        )),
        Value::List(list) => {
            events.push(Event::sequence_start(
                None,
                None,
                true,
                SequenceStyle::Block,
            ));
            for item in list {
                emit_value(item, events);
            }
            events.push(Event::sequence_end());
        }
        Value::Map(map) => emit_map(map, events),
    }
}

/// `Psych::Visitors::YAMLTree#visit_String`
fn emit_str(s: &str, events: &mut Vec<Event>) {
    // Psych's `/^[^[:word:]][^"]*$/`, where both classes match a newline too.
    let starts = std::iter::once(0).chain(s.match_indices('\n').map(|(i, _)| i + 1));
    let awkward_start = starts.into_iter().any(|start| {
        let mut chars = s[start..].chars();
        let is_word = |c: char| c.is_alphanumeric() || c == '_';
        chars.next().is_some_and(|c| !is_word(c))
            && match chars.as_str().split_once('"') {
                Some((before, _)) => before.contains('\n'),
                None => true,
            }
    });
    let digits = s.bytes().take_while(u8::is_ascii_digit).count();
    let bad_octal = s.starts_with('0')
        && s[1..digits.max(1)]
            .bytes()
            .any(|b| matches!(b, b'8' | b'9'));
    let style = if s.trim_end_matches('\n').contains('\n') || s.ends_with("\n\n") {
        ScalarStyle::Literal
    } else if s == "<<" {
        ScalarStyle::SingleQuoted
    } else if matches!(s, "y" | "Y" | "n" | "N") || awkward_start {
        ScalarStyle::DoubleQuoted
    } else if bad_octal || !matches!(tokenize(s), Ok(Value::Str(_))) {
        ScalarStyle::SingleQuoted
    } else {
        ScalarStyle::Plain
    };
    events.push(Event::scalar(None, None, s, true, true, style));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root(text: &str) -> Value {
        parse(text).unwrap().root
    }

    /// Types recorded from Psych by `tests/config/scalars.rb`.
    #[test]
    fn scalars_get_psychs_types() {
        for line in include_str!("../../tests/config/scalars.tsv").lines() {
            let (text, expected) = line.split_once('\t').unwrap();
            let actual = match parse(&format!("a: {text}\n")) {
                Ok(document) => document.root.as_map().unwrap().get("a").unwrap().inspect(),
                Err(_) => "error".into(),
            };
            assert_eq!(actual, expected, "{text}");
        }
    }

    #[test]
    fn merges_anchors_and_reports_duplicates() {
        let document = parse("a: &x\n  k: 1\n  j: 2\nb:\n  <<: *x\n  j: 3\nb: 4\n").unwrap();
        assert_eq!(
            document.root.inspect(),
            r#"{"a" => {"k" => 1, "j" => 2}, "b" => 4}"#
        );
        assert_eq!(document.duplicates, [("b".to_string(), 4, 7)]);
        assert_eq!(
            root("b: &x {k: 1}\nc:\n  <<: *x\n").inspect(),
            r#"{"b" => {"k" => 1}, "c" => {"k" => 1}}"#
        );
        assert_eq!(root("# nothing\n"), Value::Null);
        assert!(parse("a: [1\nb: 2\n").is_err());
        assert!(parse("a: 1\n---\nb: [\n").is_err());
    }

    #[test]
    fn a_small_text_cannot_use_up_memory_or_stack() {
        let mut bomb = String::from("a0: &a0 [x, x]\n");
        for i in 1..40 {
            let of = i - 1;
            bomb += &format!("a{i}: &a{i} [*a{of}, *a{of}]\n");
        }
        assert!(parse(&bomb).is_err_and(|error| error.contains("aliases")));
        let deep = "[".repeat(100_000);
        assert!(parse(&deep).is_err_and(|error| error.contains("nesting")));
    }

    /// Recorded from Psych.
    #[test]
    fn strings_are_quoted_as_psych_quotes_them() {
        let strings = [
            "\n", "#x", "# \"q\"", "\"\nz", "a\nb", "a\nb\n", "y", "089", "0.5", "", " x", "a: b",
            "null", "\u{e9}", "-", "x\n", ":a",
        ];
        let list = strings.iter().map(|text| Value::Str(text.to_string()));
        let map: Map = [("a", Value::List(list.collect()))].into_iter().collect();
        let expected = "a:\n- \"\\n\"\n- \"#x\"\n- '# \"q\"'\n- |-\n  \"\n  z\n- |-\n  a\n  b\n- |\n  a\n  \
                        b\n- \"y\"\n- '089'\n- '0.5'\n- ''\n- \" x\"\n- 'a: b'\n- 'null'\n- \u{e9}\n- \"-\"\n\
                        - 'x\n\n  '\n- \":a\"\n";
        assert_eq!(emit(&map), expected);
    }
}
