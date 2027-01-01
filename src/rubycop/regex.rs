//! Regular expressions in cops. Unlike those in config, one that gives up must
//! not count as no match.

use onig::{MatchParam, Regex as Onig, RegexOptions, Region, SearchOptions, Syntax};
use std::sync::Arc;

/// See `config::regexp`.
const ASCII_CLASSES: RegexOptions = RegexOptions::from_bits_retain(0x10000 | 0x20000 | 0x40000);

#[derive(Clone)]
pub(super) struct Regex {
    compiled: Arc<Onig>,
    pub(super) source: Box<str>,
    /// Among `i`, `m` and `x`.
    pub(super) flags: Box<str>,
}

impl std::fmt::Debug for Regex {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "/{}/{}", self.source, self.flags)
    }
}

/// It took more backtracking than we allow. Ruby has no such limit.
#[derive(Debug)]
pub(super) struct GaveUp;

/// Where a group matched, in bytes, if it did.
pub(super) type Group = Option<(usize, usize)>;

pub(super) struct Match<'r> {
    pub(super) text: super::value::Text<'r>,
    pub(super) groups: Vec<Group>,
    pub(super) names: Vec<(String, usize)>,
}

impl Regex {
    /// # Errors
    /// In words, for an invalid one or a flag that we don't know.
    pub(super) fn new(source: &str, flags: &str) -> Result<Self, String> {
        let mut options = ASCII_CLASSES;
        for flag in flags.chars() {
            options |= match flag {
                'i' => RegexOptions::REGEX_OPTION_IGNORECASE,
                'x' => RegexOptions::REGEX_OPTION_EXTEND,
                'm' => RegexOptions::REGEX_OPTION_MULTILINE,
                // It is compiled once here in any case.
                'o' => continue,
                flag => return Err(format!("a regexp with the flag `{flag}`")),
            };
        }
        let compiled = Onig::with_options(source, options, Syntax::ruby());
        let compiled = compiled.map_err(|err| err.description().to_owned())?;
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
        let mut names = Vec::new();
        self.compiled.foreach_name(|name, groups| {
            names.push((name.to_owned(), groups[0] as usize));
            true
        });
        names
    }

    pub(super) fn has_groups(&self) -> bool {
        self.compiled.captures_len() > 0
    }

    pub(super) fn is_match(&self, text: &str) -> Result<bool, GaveUp> {
        self.search(text, 0, None)
    }

    /// The groups of the first match from a byte offset on, the whole first.
    pub(super) fn groups(&self, text: &str, from: usize) -> Result<Option<Vec<Group>>, GaveUp> {
        let mut region = Region::new();
        let found = self.search(text, from, Some(&mut region))?;
        Ok(found.then(|| (0..region.len()).map(|n| region.pos(n)).collect()))
    }

    fn search(&self, text: &str, from: usize, region: Option<&mut Region>) -> Result<bool, GaveUp> {
        let options = SearchOptions::SEARCH_OPTION_NONE;
        let param = MatchParam::default();
        self.compiled
            .search_with_param(text, from, text.len(), options, region, param)
            .map(|at| at.is_some())
            .map_err(|_| GaveUp)
    }
}
