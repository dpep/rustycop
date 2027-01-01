//! Single or double quotes: RuboCop's `StringLiteralsHelp`, `StringHelp` and
//! `StringLiteralCorrector`.

use super::configurable_enforced_style::EnforcedStyle;
use super::util::{double_quotes_required, inspect, to_string_literal};
use crate::plugin::{ConfigError, CopConfig, Fixer, Kind, Node};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quotes {
    Single,
    Double,
}

impl Quotes {
    /// `EnforcedStyle: single_quotes` or `double_quotes`.
    ///
    /// # Errors
    /// On another style, or none.
    pub fn enforced(config: &CopConfig) -> Result<EnforcedStyle<Self>, ConfigError> {
        let styles = [
            ("single_quotes", Quotes::Single),
            ("double_quotes", Quotes::Double),
        ];
        EnforcedStyle::new(config, &styles)
    }

    /// Whether a literal, given its source, could have these quotes and doesn't.
    pub fn are_wrong_for(self, source: &str) -> bool {
        if source.starts_with(['%', '?']) {
            return false;
        }
        match self {
            Quotes::Single => !double_quotes_required(source),
            Quotes::Double => !single_quotes_required(source),
        }
    }

    /// Gives a plain string these quotes. Leaves strings of several parts alone.
    pub fn correct(self, fixer: &mut Fixer, node: Node<'_>) {
        if let Some(value) = node.str_value() {
            let literal = match self {
                Quotes::Single => to_string_literal(value),
                Quotes::Double => inspect(value),
            };
            fixer.replace(node, literal);
        }
    }
}

/// A `"`, a backslash before something that isn't a quote or a backslash, or what
/// double quotes would interpolate.
fn single_quotes_required(source: &str) -> bool {
    source.as_bytes().windows(2).any(|pair| match pair[0] {
        b'"' => true,
        b'\\' => !matches!(pair[1], b'\'' | b'\\'),
        b'#' => matches!(pair[1], b'@' | b'{' | b'$'),
        _ => false,
    }) || source.ends_with('"')
}

/// `inside_interpolation?`: within a `#{}` of a string, symbol or regexp.
pub fn is_inside_interpolation(node: Node<'_>) -> bool {
    let mut outside = node.ancestors().skip_while(|a| a.kind() != Kind::Begin);
    outside.any(|a| matches!(a.kind(), Kind::Dstr | Kind::Dsym | Kind::Regexp))
}
