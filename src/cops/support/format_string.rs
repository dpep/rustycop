//! The sequences of a format string: RuboCop's `FormatString`.

use crate::plugin::RubyRegex;
use std::sync::LazyLock;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Style {
    Annotated,
    Template,
    Unannotated,
}

/// A `%` sequence of a format string, other than `%%`.
pub struct Token<'t> {
    pub text: &'t str,
    pub start: usize,
    pub end: usize,
    pub style: Style,
    pub flags: String,
    pub width: &'t str,
    pub precision: &'t str,
    pub name: Option<&'t str>,
    /// The letter at its end, which a template has not.
    pub kind: Option<&'t str>,
}

/// `FormatString::SEQUENCE`
static SEQUENCE: LazyLock<RubyRegex> = LazyLock::new(|| {
    let flag = r"(?:[ #0+-]|\d+\$)";
    let number = r"(?:\d+|\*(?:\d+\$)?|\#\{.*?\})";
    let width = format!("({number})");
    let precision = format!(r"(?:\.({number}?))");
    let name = r"(?:<(\w+)>)";
    let sequence = format!(
        r"%(%)|%({flag}*)(?:(?:{width}?{precision}?{name}?|{width}?{name}{precision}?|{name}({flag}*){width}?{precision}?)([bBdiouxXeEfgGaAcps])|{width}?{precision}?(?<!\#)\{{(\w+)\}})"
    );
    RubyRegex::new(&sequence).expect("the pattern is fixed")
});

/// How many sequences there are, with each `%%`.
pub fn count_sequences(text: &str) -> usize {
    let mut from = 0;
    let sequences = std::iter::from_fn(|| {
        let (_, end) = SEQUENCE.find_from(text, from)?;
        from = end;
        Some(())
    });
    sequences.count()
}

impl<'t> Token<'t> {
    pub fn all(text: &'t str) -> Vec<Self> {
        let mut tokens = Vec::new();
        let mut from = 0;
        while let Some(groups) = SEQUENCE.captures_from(text, from) {
            let Some((start, end)) = groups[0] else {
                break;
            };
            from = end;
            // The groups of one name, of which the last that matched counts.
            let group = |places: &[usize]| {
                let matched = places.iter().rev().find_map(|&place| groups[place]);
                matched.map(|(start, end)| &text[start..end])
            };
            if group(&[1]).is_some() {
                continue;
            }
            let name = group(&[5, 7, 9, 16]);
            let style = match name {
                Some(_) if text[start..end].contains('<') => Style::Annotated,
                Some(_) => Style::Template,
                None => Style::Unannotated,
            };
            tokens.push(Self {
                text: &text[start..end],
                start,
                end,
                style,
                flags: [group(&[2]), group(&[10])]
                    .map(Option::unwrap_or_default)
                    .concat(),
                width: group(&[3, 6, 11, 14]).unwrap_or_default(),
                precision: group(&[4, 8, 12, 15]).unwrap_or_default(),
                name,
                kind: group(&[13]),
            });
        }
        tokens
    }
}
