//! Config values in a form that loads many times faster than YAML, for what is compiled into
//! this program: RuboCop's own defaults.
//!
//! Each line is a value, indented by one space for each list or mapping it is in. In a mapping
//! its key and a tab come first. The value's first character tells its type.

use super::value::Value;

/// # Panics
/// On text that `write` didn't make.
pub(super) fn read(text: &str) -> Value {
    let mut lines = text.lines().peekable();
    let first = lines.next().expect("a value");
    value(first, 1, &mut lines)
}

type Lines<'t> = std::iter::Peekable<std::str::Lines<'t>>;

/// What a line says after its key. `depth` is that of the values inside.
fn value(line: &str, depth: usize, lines: &mut Lines<'_>) -> Value {
    let (kind, text) = line.split_at(1);
    match kind {
        "~" => Value::Null,
        "+" => Value::Bool(true),
        "-" => Value::Bool(false),
        "i" => Value::Int(text.parse().expect("an integer")),
        "f" => Value::Float(text.parse().expect("a float")),
        "'" => Value::Str(unescape(text)),
        ":" => Value::Symbol(unescape(text)),
        "/" => Value::Regexp(unescape(text)),
        "[" => {
            let mut list = Vec::new();
            while let Some(line) = inside(depth, lines) {
                list.push(value(line, depth + 1, lines));
            }
            Value::List(list)
        }
        "{" => {
            let entries = std::iter::from_fn(|| {
                let (key, line) = inside(depth, lines)?.split_once('\t').expect("a key");
                Some((unescape(key), value(line, depth + 1, lines)))
            });
            Value::Map(entries.collect())
        }
        _ => panic!("no such type: {kind}"),
    }
}

/// The next line, if it is indented that far.
fn inside<'t>(depth: usize, lines: &mut Lines<'t>) -> Option<&'t str> {
    let is_inside = |line: &&str| line.bytes().take(depth).filter(|b| *b == b' ').count() == depth;
    lines.next_if(is_inside).map(|line| &line[depth..])
}

fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('\\') {
        out.push_str(before);
        out.push(match after.as_bytes()[0] {
            b'n' => '\n',
            b't' => '\t',
            b'r' => '\r',
            b's' => ' ',
            _ => '\\',
        });
        rest = &after[1..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Map, yaml};

    fn write(value: &Value, depth: usize, out: &mut String) {
        let (kind, text) = match value {
            Value::Null => ('~', String::new()),
            Value::Bool(true) => ('+', String::new()),
            Value::Bool(false) => ('-', String::new()),
            Value::Int(number) => ('i', number.to_string()),
            Value::Float(number) => ('f', format!("{number:?}")),
            Value::Str(text) => ('\'', escape(text)),
            Value::Symbol(text) => (':', escape(text)),
            Value::Regexp(text) => ('/', escape(text)),
            Value::List(_) => ('[', String::new()),
            Value::Map(_) => ('{', String::new()),
        };
        out.push(kind);
        out.push_str(&text);
        out.push('\n');
        let indent = " ".repeat(depth);
        for value in value.as_list().unwrap_or_default() {
            out.push_str(&indent);
            write(value, depth + 1, out);
        }
        for (key, value) in value.as_map().into_iter().flat_map(Map::iter) {
            out.push_str(&format!("{indent}{}\t", escape(key)));
            write(value, depth + 1, out);
        }
    }

    fn escape(text: &str) -> String {
        let text = text.replace('\\', "\\\\").replace('\n', "\\n");
        let text = text.replace('\t', "\\t").replace('\r', "\\r");
        // It would be taken for the indentation.
        match text.strip_prefix(' ') {
            Some(rest) => format!("\\s{rest}"),
            None => text,
        }
    }

    #[test]
    fn values_come_back() {
        let yaml = "a: [~, yes, no, -3, 1.0, .inf, [], {}, [[1], {b: ' x'}]]\n' s': :sym\n\
                    \"k\\\\n\\t \": \"\\\\n\\n\\r\\té\\\\\"\nr: !ruby/regexp /a\\n'/i\n'': ''\n";
        let value = yaml::parse(yaml).unwrap().root;
        let mut text = String::new();
        write(&value, 1, &mut text);
        assert_eq!(read(&text), value, "{text}");
    }

    /// `WRITE_DEFAULTS=1 cargo test compact` writes the file after a change of `default.yml`.
    #[test]
    fn defaults_are_those_of_the_yaml() {
        let value = yaml::parse(include_str!("data/default.yml")).unwrap().root;
        let mut text = String::new();
        write(&value, 1, &mut text);
        if std::env::var_os("WRITE_DEFAULTS").is_some() {
            let path = concat!(env!("CARGO_MANIFEST_DIR"), "/src/config/data/default.txt");
            return std::fs::write(path, &text).unwrap();
        }
        assert!(
            text == super::super::loader::DEFAULTS,
            "default.txt is out of date"
        );
        assert_eq!(read(&text), value);
    }
}
