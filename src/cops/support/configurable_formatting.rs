//! Names that have to be in some format: RuboCop's `ConfigurableFormatting`, with
//! `ConfigurableNaming` and `ConfigurableNumbering`.

use super::allowed_pattern::AllowedPatterns;
use super::configurable_enforced_style::EnforcedStyle;
use crate::plugin::{ConfigError, CopConfig, Cx, Kind, Node, RubyRegex, Span};
use std::borrow::Cow;
use std::sync::LazyLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    SnakeCase,
    CamelCase,
    /// Of numbers: `a_1`.
    SnakeNumber,
    /// `a1`
    NormalNumber,
    /// `a`
    NoNumber,
}

/// For `NameFormat::new`, in the order of RuboCop's `SupportedStyles`.
pub const NAMING: [(&str, Format); 2] = [
    ("snake_case", Format::SnakeCase),
    ("camelCase", Format::CamelCase),
];
pub const NUMBERING: [(&str, Format); 3] = [
    ("snake_case", Format::SnakeNumber),
    ("normalcase", Format::NormalNumber),
    ("non_integer", Format::NoNumber),
];

impl Format {
    pub fn fits(self, name: &str) -> bool {
        let is_snake = |b: &u8| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'_';
        match self {
            // Nearly all names.
            Format::SnakeCase if !name.is_empty() && name.as_bytes().iter().all(is_snake) => true,
            Format::SnakeCase | Format::CamelCase if !name.is_ascii() || name.contains('\n') => {
                self.regex().is_match(name)
            }
            Format::SnakeCase => {
                let name = without_ends(name).as_bytes();
                !name.is_empty() && name.iter().all(is_snake)
            }
            Format::CamelCase => {
                let name = without_ends(name);
                let word = name.strip_prefix('_').unwrap_or(name);
                name == "_"
                    || word.starts_with(|c: char| c.is_ascii_lowercase())
                        && word.bytes().all(|b| b.is_ascii_alphanumeric())
            }
            _ => self.fits_number(name),
        }
    }

    fn fits_number(self, name: &str) -> bool {
        let before = name.trim_end_matches(|c: char| c.is_ascii_digit());
        if before.len() == name.len() {
            return !name.is_empty();
        }
        // `_1` is a parameter that a block doesn't name.
        match before {
            "" => true,
            "_" => true,
            _ => match self {
                Format::SnakeNumber => before.ends_with('_'),
                Format::NormalNumber => !before.ends_with('_'),
                _ => false,
            },
        }
    }

    fn regex(self) -> &'static RubyRegex {
        static REGEXES: LazyLock<[RubyRegex; 2]> = LazyLock::new(|| {
            [
                r"^@{0,2}[\d[[:lower:]]_]+[!?=]?$",
                r"^@{0,2}(?:_|_?[[[:lower:]]][\d[[:lower:]][[:upper:]]]*)[!?=]?$",
            ]
            .map(|regex| RubyRegex::new(regex).expect("the pattern is fixed"))
        });
        &REGEXES[usize::from(self == Format::CamelCase)]
    }
}

/// Without a sigil, and without a method name's last character.
fn without_ends(name: &str) -> &str {
    let name = name.strip_prefix('@').unwrap_or(name);
    let name = name.strip_prefix('@').unwrap_or(name);
    name.strip_suffix(['!', '?', '=']).unwrap_or(name)
}

/// The format that a cop's config asks for.
pub struct NameFormat {
    style: EnforcedStyle<Format>,
    formats: &'static [(&'static str, Format)],
    allowed: AllowedPatterns,
}

impl NameFormat {
    /// # Errors
    /// On a style that isn't among them, or a pattern that isn't a valid regexp.
    pub fn new(
        config: &CopConfig,
        formats: &'static [(&'static str, Format)],
    ) -> Result<Self, ConfigError> {
        Ok(Self {
            style: EnforcedStyle::new(config, formats)?,
            formats,
            allowed: AllowedPatterns::new(config)?,
        })
    }

    /// `matches_allowed_pattern?`
    pub fn is_allowed(&self, name: &str) -> bool {
        self.allowed.allow(name)
    }

    /// `check_name`. `message` gets the style's name.
    pub fn check<'a>(
        &self,
        node: Node<'a>,
        name: &str,
        at: impl FnOnce() -> Span,
        message: impl FnOnce(&str) -> Cow<'static, str>,
        cx: &mut Cx<'a>,
    ) {
        let chosen = self.style.chosen();
        if self.is_valid(node, name, chosen) {
            self.style.correct_style_detected(cx);
            return;
        }
        let style = self.formats.iter().find(|(_, format)| *format == chosen);
        let message = message(style.expect("one of them").0);
        cx.offense_with_fix(at(), message, |_, cx| {
            let mut others = self.formats.iter().map(|(_, format)| *format);
            match others.find(|other| *other != chosen && self.is_valid(node, name, *other)) {
                Some(other) => self.style.unexpected_style_detected(other, cx),
                None => cx.no_acceptable_style(),
            }
        });
    }

    fn is_valid(&self, node: Node<'_>, name: &str, format: Format) -> bool {
        format.fits(name) || self.is_allowed(name) || is_class_emitter(node, name)
    }
}

/// `def self.Foo` beside `class Foo`.
fn is_class_emitter(node: Node<'_>, name: &str) -> bool {
    if node.kind() != Kind::Defs {
        return false;
    }
    let around = node.ancestors().find(|node| node.kind() != Kind::Defs);
    around.is_some_and(|around| {
        let mut classes = around
            .children()
            .filter(|child| child.kind() == Kind::Class);
        classes.any(|class| class.identifier().is_some_and(|id| id.source() == name))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The quick answer for ASCII is the regexp's.
    #[test]
    fn names_are_read_as_the_regexps_do() {
        let parts = [
            "", "@", "@@", "_", "a", "B", "1", "aB", "a_b", "$", "a\nB", "é", "É", "aÉ",
        ];
        for start in parts {
            for middle in parts {
                for end in ["", "!", "?", "=", "==", "_", "1", "b", "C"] {
                    let name = format!("{start}{middle}{end}");
                    for format in [Format::SnakeCase, Format::CamelCase] {
                        let expected = format.regex().is_match(&name);
                        assert_eq!(format.fits(&name), expected, "{name:?} {format:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn numbers_are_read_as_the_regexps_do() {
        let regexes = [
            (Format::SnakeNumber, r"(?:\D|_\d+|\A\d+)\z"),
            (Format::NormalNumber, r"(?:\D|[^_\d]\d+|\A\d+)\z|\A_\d+\z"),
            (Format::NoNumber, r"(\D|\A\d+)\z|\A_\d+\z"),
        ];
        for (format, regex) in regexes {
            let regex = RubyRegex::new(regex).unwrap();
            for name in [
                "", "1", "_1", "__1", "a1", "a_1", "a_1_2", "a1b", "1a1", "@1", "a_", "1_1",
            ] {
                assert_eq!(
                    format.fits(name),
                    regex.is_match(name),
                    "{name:?} {format:?}"
                );
            }
        }
    }
}
