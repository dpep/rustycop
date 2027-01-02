//! Adapted from rubocop-rspec's `rspec/example_wording.rb` (MIT, Copyright (c) 2014 Ian MacLeod).

use crate::cops::support::util::is_space;
use crate::plugin::{
    ConfigError, Cop, CopDef, Cx, Interests, Kind, Node, Part, RubyRegex, Span, Value,
};
use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::LazyLock;

const SHOULD: &str = "Do not use should when describing your tests.";
const WILL: &str = "Do not use the future tense when describing your tests.";
const IT: &str = "Do not repeat 'it' when describing your tests.";
const INSUFFICIENT: &str = "Your example description is insufficient.";

macro_rules! regex {
    ($literal:expr) => {
        LazyLock::new(|| RubyRegex::from_literal($literal).expect("the pattern is fixed"))
    };
}

static SHOULD_PREFIX: LazyLock<RubyRegex> = regex!(r"/\Ashould(?:n't|n’t)?\b/i");
static WILL_PREFIX: LazyLock<RubyRegex> = regex!(r"/\A(?:will|won't|won’t)\b/i");
static IT_PREFIX: LazyLock<RubyRegex> = regex!(r"/\Ait /i");

/// With what each becomes. The first one that fits counts.
static NEGATIONS: [(LazyLock<RubyRegex>, &str); 4] = [
    (regex!(r"/\Ashould(?:n't|n’t| not)\b be\b/i"), "is not"),
    (regex!(r"/\Ashould(?:n't|n’t| not)\b/i"), "does not"),
    (regex!(r"/\Awill not\b/i"), "does not"),
    (regex!(r"/\Awo(?:n't|n’t)\b/i"), "does not"),
];
static ES_SUFFIX: LazyLock<RubyRegex> = regex!(r"/(?:o|s|x|ch|sh|z)\z/i");
static IES_SUFFIX: LazyLock<RubyRegex> = regex!(r"/[^aeou]y\z/i");

pub(crate) fn def() -> CopDef {
    CopDef::new("RSpec/ExampleWording", |config| {
        let transforms = config.get("CustomTransform").and_then(Value::as_map);
        let transforms = transforms.into_iter().flat_map(|map| map.iter());
        let text = |value: &Value| value.as_str().map(str::to_owned);
        let transforms = transforms.map(|(word, to)| Some((word.to_owned(), text(to)?)));
        let transforms = transforms.collect::<Option<_>>();
        let disallowed = config.names("DisallowedExamples");
        Ok(ExampleWording {
            transforms: transforms
                .ok_or_else(|| ConfigError("CustomTransform has more than strings".into()))?,
            ignored: config.names("IgnoredWords"),
            disallowed: disallowed
                .iter()
                .map(|example| preprocess(example))
                .collect(),
        })
    })
}

struct ExampleWording {
    transforms: HashMap<String, String>,
    ignored: Vec<String>,
    disallowed: Vec<String>,
}

impl Cop for ExampleWording {
    fn interests(&self) -> Interests {
        Interests::new().plain_blocks_of(&["it"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let call = node.send_node().filter(|call| call.kind() == Kind::Send);
        let Some(description) = call.and_then(Node::first_argument) else {
            return;
        };
        let start = match description.kind() {
            Kind::Str => Some(description),
            Kind::Dstr => description
                .first_child()
                .filter(|it| it.kind() == Kind::Str),
            _ => None,
        };
        let Some(start) = start else {
            return;
        };
        let Some(start) = start.str_value() else {
            return cx.hand_over("RuboCop fails on a description that isn't valid UTF-8");
        };
        let message = match prefix(start) {
            Some(message) => message,
            None if self.is_insufficient(description) => INSUFFICIENT,
            None => return,
        };
        let docstring = docstring(description);
        cx.offense_with_fix(docstring, message, |fixer, cx| {
            if message != INSUFFICIENT && !description.is_heredoc() {
                let code = match is_delimited(description) {
                    true => Cow::Borrowed(cx.text(docstring)),
                    false => text(description),
                };
                fixer.replace(docstring, self.reworded(&code));
            }
        });
    }
}

impl ExampleWording {
    fn is_insufficient(&self, description: Node<'_>) -> bool {
        let text = text(description);
        // Few start like one, which costs less to see.
        let first = text.chars().find(|c| !is_trimmed(*c));
        let first = first.and_then(|first| first.to_lowercase().next());
        let mut disallowed = self.disallowed.iter();
        disallowed.any(|it| it.chars().next() == first)
            && self.disallowed.contains(&preprocess(&text))
    }

    /// `replacement_text`
    fn reworded(&self, text: &str) -> String {
        if !SHOULD_PREFIX.is_match(text) && !WILL_PREFIX.is_match(text) {
            let end = IT_PREFIX.find(text).map_or(0, |(_, end)| end);
            return text[end..].to_owned();
        }
        for (prefix, replacement) in &NEGATIONS {
            if let Some((_, end)) = prefix.find(text) {
                let (matched, rest) = text.split_at(end);
                return match is_uppercase(matched) {
                    true => replacement.to_uppercase() + rest,
                    false => replacement.to_string() + rest,
                };
            }
        }
        let words = text.split(is_space).filter(|word| !word.is_empty());
        let mut words: Vec<Cow<'_, str>> = words.skip(1).map(Cow::Borrowed).collect();
        let is_ignored = |word: &str| self.ignored.iter().any(|it| it.eq_ignore_ascii_case(word));
        if let Some(verb) = words.iter_mut().find(|word| !is_ignored(word)) {
            *verb = Cow::Owned(self.third_person(verb));
        }
        words.join(" ")
    }

    /// `substitute`
    fn third_person(&self, word: &str) -> String {
        if let Some(replacement) = self.transforms.get(word) {
            return replacement.clone();
        }
        let (stem, suffix) = if ES_SUFFIX.is_match(word) {
            (word, "es")
        } else if IES_SUFFIX.is_match(word) {
            (&word[..word.len() - 1], "ies")
        } else {
            (word, "s")
        };
        // The Ruby looks at the stem alone.
        match is_uppercase(stem) {
            true => format!("{stem}{}", suffix.to_uppercase()),
            false => format!("{stem}{suffix}"),
        }
    }
}

/// What is wrong with how it starts.
fn prefix(text: &str) -> Option<&'static str> {
    // Few start like one, or with a letter like `ſ` that is the same as `s` to a regexp.
    let first = *text.as_bytes().first()?;
    let starts_with = |word: &str| {
        let start = text.as_bytes().get(..word.len());
        start.is_some_and(|start| start.eq_ignore_ascii_case(word.as_bytes()))
    };
    let starts = ["should", "wi", "wo", "it "];
    if first.is_ascii() && !starts.into_iter().any(starts_with) {
        return None;
    }
    let prefixes = [
        (&SHOULD_PREFIX, SHOULD),
        (&WILL_PREFIX, WILL),
        (&IT_PREFIX, IT),
    ];
    let mut prefixes = prefixes.into_iter();
    prefixes.find_map(|(prefix, message)| prefix.is_match(text).then_some(message))
}

fn is_delimited(node: Node<'_>) -> bool {
    !node.is_heredoc() && node.loc(Part::Begin).is_some() && node.loc(Part::End).is_some()
}

/// What is between the quotes, or all but the first and last character.
fn docstring(node: Node<'_>) -> Span {
    match (node.loc(Part::Begin), node.loc(Part::End)) {
        (Some(begin), Some(end)) if !node.is_heredoc() => Span::new(begin.end, end.start),
        _ => {
            let last = node.source().chars().next_back().map_or(0, char::len_utf8);
            Span::new(node.span().start + 1, node.span().end - last as u32)
        }
    }
}

/// Its value, with interpolation as written.
fn text(node: Node<'_>) -> Cow<'_, str> {
    match node.kind() {
        Kind::Dstr => node
            .children()
            .map(|part| text(part).into_owned())
            .collect(),
        Kind::Str => Cow::Borrowed(node.str_value().unwrap_or_default()),
        _ => Cow::Borrowed(node.source()),
    }
}

fn is_trimmed(c: char) -> bool {
    is_space(c) || c == '\0'
}

/// Without space around it, or several in a row, and in lower case.
fn preprocess(text: &str) -> String {
    let text = text.trim_matches(is_trimmed);
    let mut squeezed = String::with_capacity(text.len());
    for c in text.chars() {
        if c != ' ' || !squeezed.ends_with(' ') {
            squeezed.push(c);
        }
    }
    squeezed.to_lowercase()
}

fn is_uppercase(word: &str) -> bool {
    word.to_uppercase() == word
}
