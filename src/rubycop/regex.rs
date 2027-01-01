//! Regular expressions in cops. Unlike those in config, one that gives up must
//! not count as no match.

pub(super) use crate::config::Group;
use crate::config::{GaveUp, RubyRegex};
use std::sync::Arc;

#[derive(Clone)]
pub(super) struct Regex {
    compiled: Arc<RubyRegex>,
    pub(super) source: Box<str>,
    /// Among `i`, `m` and `x`.
    pub(super) flags: Box<str>,
}

impl std::fmt::Debug for Regex {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "/{}/{}", self.source, self.flags)
    }
}

pub(super) struct Match<'r> {
    pub(super) text: super::value::Text<'r>,
    pub(super) groups: Vec<Group>,
    pub(super) names: Vec<(String, usize)>,
}

impl Regex {
    /// # Errors
    /// In words, for an invalid one or a flag that we don't know.
    pub(super) fn new(source: &str, flags: &str) -> Result<Self, String> {
        // `o` changes nothing here: it is compiled once in any case.
        if let Some(flag) = flags.chars().find(|flag| !"imxo".contains(*flag)) {
            return Err(format!("a regexp with the flag `{flag}`"));
        }
        let compiled = RubyRegex::with_flags(source, flags)?;
        Ok(Self {
            compiled: Arc::new(compiled),
            source: source.into(),
            flags: flags.chars().filter(|&flag| flag != 'o').collect(),
        })
    }

    /// `(?mi-x:...)`, which means the same inside another one.
    pub(super) fn to_s(&self) -> String {
        let (mut on, mut off) = (String::new(), String::new());
        for flag in ["m", "i", "x"] {
            let is_set = self.flags.contains(flag);
            if is_set { &mut on } else { &mut off }.push_str(flag);
        }
        let off = if off.is_empty() {
            off
        } else {
            format!("-{off}")
        };
        format!("(?{on}{off}:{})", self.source)
    }

    pub(super) fn names(&self) -> Vec<(String, usize)> {
        self.compiled.names()
    }

    pub(super) fn is_match(&self, text: &str) -> Result<bool, GaveUp> {
        self.compiled.try_is_match(text)
    }

    /// The groups of the first match from a byte offset on, the whole first.
    pub(super) fn groups(&self, text: &str, from: usize) -> Result<Option<Vec<Group>>, GaveUp> {
        self.compiled.try_captures_from(text, from)
    }
}
