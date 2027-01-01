//! Options that list names: RuboCop's `AllowedIdentifiers`, `ForbiddenIdentifiers` and
//! `ForbiddenPattern`.

use super::allowed_methods::values;
use super::allowed_pattern::regexps;
use crate::plugin::{ConfigError, CopConfig, RubyRegex};

/// Names without their sigils. Asked for almost every name in a file, and the answer is
/// nearly always no.
pub struct Identifiers {
    names: Vec<String>,
    /// The bytes that some name starts with.
    first_bytes: [bool; 256],
}

impl Identifiers {
    pub fn allowed(config: &CopConfig) -> Self {
        Self::of(config, "AllowedIdentifiers")
    }

    fn of(config: &CopConfig, option: &str) -> Self {
        let names = values(config, &[option]).into_iter();
        let names: Vec<String> = names
            .filter_map(|name| name.as_str().map(str::to_owned))
            .collect();
        let mut first_bytes = [false; 256];
        for byte in names.iter().filter_map(|name| name.bytes().next()) {
            first_bytes[usize::from(byte)] = true;
        }
        Self { names, first_bytes }
    }

    /// `allowed_identifier?`, for a name with its sigil.
    pub fn has(&self, name: &str) -> bool {
        let is_sigil = |byte: &u8| matches!(byte, b'@' | b'$');
        let first = name.bytes().find(|byte| !is_sigil(byte));
        first.is_some_and(|first| self.first_bytes[usize::from(first)])
            && self.names.iter().any(|known| {
                let name = name.bytes().filter(|byte| !is_sigil(byte));
                name.eq(known.bytes())
            })
    }
}

/// What `ForbiddenIdentifiers` and `ForbiddenPatterns` say.
pub struct ForbiddenNames {
    names: Identifiers,
    patterns: Vec<RubyRegex>,
}

impl ForbiddenNames {
    /// # Errors
    /// On a pattern that isn't a valid regexp.
    pub fn new(config: &CopConfig) -> Result<Self, ConfigError> {
        Ok(Self {
            names: Identifiers::of(config, "ForbiddenIdentifiers"),
            patterns: regexps("ForbiddenPatterns", &values(config, &["ForbiddenPatterns"]))?,
        })
    }

    pub fn is_empty(&self) -> bool {
        self.names.names.is_empty() && self.patterns.is_empty()
    }

    /// `forbidden_name?`
    pub fn has(&self, name: &str) -> bool {
        self.names.has(name) || self.patterns.iter().any(|pattern| pattern.is_match(name))
    }
}
