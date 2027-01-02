//! The `AllowedPatterns` option: RuboCop's `AllowedPattern`.

use super::allowed_methods::values;
use crate::plugin::{ConfigError, CopConfig, RubyRegex, Value};

#[derive(Debug, Default)]
pub struct AllowedPatterns(Vec<RubyRegex>);

impl AllowedPatterns {
    /// # Errors
    /// On a pattern that isn't a valid regexp.
    pub fn new(config: &CopConfig) -> Result<Self, ConfigError> {
        let mut patterns = values(config, &["AllowedPatterns", "IgnoredPatterns"]);
        let methods = values(config, &["IgnoredMethods", "ExcludedMethods"]);
        if methods
            .iter()
            .any(|value| matches!(value, Value::Regexp(_)))
        {
            patterns.extend(methods);
        }
        regexps("AllowedPatterns", &patterns).map(Self)
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// `matches_allowed_pattern?`. For `allowed_line?`, pass the whole line.
    pub fn allow(&self, text: &str) -> bool {
        self.0.iter().any(|pattern| pattern.is_match(text))
    }
}

/// The patterns of an option with another name.
///
/// # Errors
/// On a pattern that isn't a valid regexp.
pub fn patterns_of(config: &CopConfig, option: &str) -> Result<Vec<RubyRegex>, ConfigError> {
    regexps(option, &values(config, &[option]))
}

/// Each of an option's patterns.
pub(super) fn regexps(option: &str, patterns: &[&Value]) -> Result<Vec<RubyRegex>, ConfigError> {
    let compile = |value: &&Value| {
        let pattern = match value {
            Value::Regexp(literal) => RubyRegex::from_literal(literal),
            Value::Str(source) => RubyRegex::new(source),
            _ => Err("not a regexp or a string".to_owned()),
        };
        pattern.map_err(|error| ConfigError(format!("{option}: {error}")))
    };
    patterns.iter().map(compile).collect()
}
