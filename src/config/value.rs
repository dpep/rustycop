use indexmap::IndexMap;
use rustc_hash::FxBuildHasher;
use std::sync::Arc;

/// A config value with the type Psych gives it.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Value {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    Symbol(String),
    /// A `!ruby/regexp`, as written: `/foo/i`.
    Regexp(String),
    List(Vec<Value>),
    Map(Map),
}

/// A mapping in the order it was written, as a Ruby hash keeps it. A symbol
/// key keeps its colon, as in `:any?`; other keys are converted with `to_s`.
///
/// A clone is cheap: both share the entries until one of them changes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Map(Arc<IndexMap<String, Value, FxBuildHasher>>);

impl Map {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get(&self, key: &str) -> Option<&Value> {
        self.0.get(key)
    }

    /// Replacing a value keeps the key's place.
    pub fn insert(&mut self, key: impl Into<String>, value: Value) -> Option<Value> {
        Arc::make_mut(&mut self.0).insert(key.into(), value)
    }

    pub fn contains_key(&self, key: &str) -> bool {
        self.0.contains_key(key)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &Value)> {
        self.0.iter().map(|(key, value)| (key.as_str(), value))
    }

    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.0.keys().map(String::as_str)
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(crate) fn get_mut(&mut self, key: &str) -> Option<&mut Value> {
        if !self.contains_key(key) {
            return None;
        }
        Arc::make_mut(&mut self.0).get_mut(key)
    }

    pub(crate) fn iter_mut(&mut self) -> impl Iterator<Item = (&str, &mut Value)> {
        let entries = Arc::make_mut(&mut self.0).iter_mut();
        entries.map(|(key, value)| (key.as_str(), value))
    }

    pub(crate) fn remove(&mut self, key: &str) -> Option<Value> {
        if !self.contains_key(key) {
            return None;
        }
        Arc::make_mut(&mut self.0).shift_remove(key)
    }

    /// Whether this is a clone of the other, and neither has changed since.
    pub(crate) fn shares_with(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    /// The value at `key` if it is a mapping.
    pub(crate) fn section(&self, key: &str) -> Option<&Map> {
        self.get(key).and_then(Value::as_map)
    }
}

impl<K: Into<String>> FromIterator<(K, Value)> for Map {
    fn from_iter<I: IntoIterator<Item = (K, Value)>>(iter: I) -> Self {
        let entries = iter.into_iter().map(|(k, v)| (k.into(), v));
        Self(Arc::new(entries.collect()))
    }
}

impl IntoIterator for Map {
    type Item = (String, Value);
    type IntoIter = indexmap::map::IntoIter<String, Value>;

    fn into_iter(self) -> Self::IntoIter {
        Arc::unwrap_or_clone(self.0).into_iter()
    }
}

impl Value {
    /// Everything but `nil` and `false`, as in Ruby.
    pub fn is_truthy(&self) -> bool {
        !matches!(self, Value::Null | Value::Bool(false))
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Value::Bool(b) => Some(*b),
            _ => None,
        }
    }

    pub fn as_int(&self) -> Option<i64> {
        match self {
            Value::Int(i) => Some(*i),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_list(&self) -> Option<&[Value]> {
        match self {
            Value::List(list) => Some(list),
            _ => None,
        }
    }

    pub fn as_map(&self) -> Option<&Map> {
        match self {
            Value::Map(map) => Some(map),
            _ => None,
        }
    }

    /// The strings of a list; other elements are dropped.
    pub fn strings(&self) -> impl Iterator<Item = &str> {
        self.as_list()
            .unwrap_or_default()
            .iter()
            .filter_map(Value::as_str)
    }

    /// Ruby's `Array(value)`.
    pub(crate) fn to_list(&self) -> Vec<Value> {
        match self {
            Value::Null => Vec::new(),
            Value::List(list) => list.clone(),
            other => vec![other.clone()],
        }
    }

    /// Ruby's `to_f`.
    pub fn to_f(&self) -> f64 {
        match self {
            Value::Int(i) => *i as f64,
            Value::Float(f) => *f,
            Value::Str(s) => leading_float(s),
            _ => 0.0,
        }
    }

    /// Ruby's `inspect`.
    pub fn inspect(&self) -> String {
        match self {
            Value::Null => "nil".into(),
            Value::Str(s) => inspect_str(s),
            Value::Symbol(s) if is_plain_symbol(s) => {
                format!(":{s}")
            }
            Value::Symbol(s) => format!(":{}", inspect_str(s)),
            Value::List(list) => {
                let items: Vec<_> = list.iter().map(Value::inspect).collect();
                format!("[{}]", items.join(", "))
            }
            Value::Map(map) if map.is_empty() => "{}".into(),
            Value::Map(map) => {
                let items: Vec<_> = map
                    .iter()
                    .map(|(k, v)| match k.strip_prefix(':') {
                        Some(name) if is_word_symbol(name) => format!("{name}: {}", v.inspect()),
                        Some(name) => format!("{}: {}", inspect_str(name), v.inspect()),
                        None => format!("{} => {}", inspect_str(k), v.inspect()),
                    })
                    .collect();
                format!("{{{}}}", items.join(", "))
            }
            other => other.to_string(),
        }
    }
}

/// Ruby's `to_s`.
impl std::fmt::Display for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Value::Null => Ok(()),
            Value::Bool(b) => write!(f, "{b}"),
            Value::Int(i) => write!(f, "{i}"),
            Value::Float(x) => f.write_str(&float_to_s(*x)),
            Value::Str(s) | Value::Symbol(s) | Value::Regexp(s) => f.write_str(s),
            Value::List(_) | Value::Map(_) => f.write_str(&self.inspect()),
        }
    }
}

pub(crate) fn float_to_s(x: f64) -> String {
    if x.is_nan() {
        "NaN".into()
    } else if x.is_infinite() {
        if x > 0.0 { "Infinity" } else { "-Infinity" }.into()
    } else if x != 0.0 && !(1e-4..1e16).contains(&x.abs()) {
        let text = format!("{x:e}");
        let (mantissa, exponent) = text.split_once('e').unwrap_or((&text, "0"));
        let point = if mantissa.contains('.') { "" } else { ".0" };
        let exponent: i32 = exponent.parse().unwrap_or(0);
        let sign = if exponent < 0 { '-' } else { '+' };
        format!("{mantissa}{point}e{sign}{:02}", exponent.abs())
    } else {
        format!("{x:?}")
    }
}

fn inspect_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '#' if chars.peek().is_some_and(|next| "{$@".contains(*next)) => out.push_str("\\#"),
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn leading_float(s: &str) -> f64 {
    let s = s.trim_start();
    let mut end = 0;
    let mut seen_dot = false;
    for (i, c) in s.char_indices() {
        let ok = c.is_ascii_digit()
            || (i == 0 && matches!(c, '-' | '+'))
            || (c == '.' && !std::mem::replace(&mut seen_dot, true));
        if !ok {
            break;
        }
        end = i + 1;
    }
    s[..end].trim_end_matches('.').parse().unwrap_or(0.0)
}
/// Whether Ruby prints the symbol without quotes.
fn is_plain_symbol(name: &str) -> bool {
    const OPERATORS: [&str; 28] = [
        "!", "!=", "!~", "%", "&", "*", "**", "+", "+@", "-", "-@", "/", "<", "<<", "<=", "<=>",
        "==", "===", "=~", ">", ">=", ">>", "[]", "[]=", "^", "`", "|", "~",
    ];
    if OPERATORS.contains(&name) {
        return true;
    }
    is_word_symbol(name)
}

/// As a key before a colon, an operator does get quotes.
fn is_word_symbol(name: &str) -> bool {
    let word = name.strip_suffix(['?', '!', '=']).unwrap_or(name);
    !word.is_empty()
        && !word.starts_with(|c: char| c.is_ascii_digit())
        && word.chars().all(|c| c.is_alphanumeric() || c == '_')
}
