//! Which of our cops and formats hold for a RuboCop other than the reference.
//! DESIGN.md D13 has the reasons.

use crate::cli::lint::{FileReport, Linter, Request, SYNTAX, Target};
use crate::config::{CopSet, PluginConfig, Registry};
use std::collections::{HashMap, HashSet};
use std::ops::ControlFlow;
use std::sync::{Arc, LazyLock};

/// The release whose behavior and output we match.
pub(crate) const REFERENCE: &str = "1.93.0";

/// Written by `script/versions.py` from what both versions answered. Cops and
/// formats that are not named have no evidence, or differ.
const TABLE: &str = include_str!("versions.tsv");

/// A RuboCop release that was compared with the reference.
#[derive(Debug)]
pub(crate) struct Version {
    pub(crate) number: &'static str,
    /// Kinds and names of the rows that list it.
    same: HashSet<[&'static str; 2]>,
}

impl Version {
    /// `None` without evidence, and for the reference itself.
    pub(crate) fn find(number: &str) -> Option<&'static Self> {
        static ALL: LazyLock<Vec<Version>> = LazyLock::new(|| read(TABLE));
        ALL.iter().find(|version| version.number == number)
    }

    /// Whether the version gave the reference's answers wherever it was asked.
    /// `corrections` counts those in, which a plain run doesn't show.
    pub(crate) fn has_same_cop(&self, cop: &str, corrections: bool) -> bool {
        self.same.contains(&["cop", cop]) || (!corrections && self.same.contains(&["lint", cop]))
    }

    pub(crate) fn has_same_format(&self, name: &str) -> bool {
        self.same.contains(&["format", name])
    }
}

/// A linter with no more than what holds for a version.
pub(crate) struct Like<'a> {
    pub(crate) version: &'a Version,
    pub(crate) linter: &'a dyn Linter,
    /// Whether the run shows or applies corrections.
    pub(crate) corrections: bool,
}

impl Linter for Like<'_> {
    /// Cops of plugins don't come with RuboCop, and hold for any. Whether a file
    /// parses is for both to say, see `fallback`.
    fn has(&self, cop: &str) -> bool {
        static CORE: LazyLock<Registry> = LazyLock::new(Registry::core);
        let is_same = |cop| self.version.has_same_cop(cop, self.corrections);
        let holds = |cop| is_same(cop) || CORE.index(cop).is_none();
        self.linter.has(cop) && (cop == SYNTAX || holds(cop))
    }

    fn plugins(&self) -> Arc<[PluginConfig]> {
        self.linter.plugins()
    }

    /// The other cops are not even built: they may not know their settings here.
    fn lint(
        &self,
        targets: &[Target],
        request: &Request,
        each: &mut dyn FnMut(usize, FileReport) -> ControlFlow<()>,
    ) -> Result<(), String> {
        let mut sets: HashMap<*const CopSet, Arc<CopSet>> = HashMap::new();
        let targets: Vec<Target> = targets
            .iter()
            .map(|target| {
                let fewer = || Arc::new(target.cops.retain(|cop| self.has(cop)));
                let key = Arc::as_ptr(&target.cops);
                Target {
                    path: target.path.clone(),
                    cops: sets.entry(key).or_insert_with(fewer).clone(),
                }
            })
            .collect();
        self.linter.lint(&targets, request, each)
    }
}

/// The two fields after `kind`.
fn rows<'t>(table: &'t str, kind: &'t str) -> impl Iterator<Item = [&'t str; 2]> {
    table.lines().filter_map(move |line| {
        let (name, versions) = line
            .strip_prefix(kind)?
            .strip_prefix('\t')?
            .split_once('\t')?;
        Some([name, versions])
    })
}

/// Nothing if the table was made for another reference.
fn read(table: &'static str) -> Vec<Version> {
    if rows(table, "reference").all(|[number, _]| number != REFERENCE) {
        return Vec::new();
    }
    rows(table, "version")
        .map(|[number, _]| {
            let named = ["cop", "lint", "format"].into_iter().flat_map(|kind| {
                let rows = rows(table, kind);
                rows.filter(|row| row[1].split(' ').any(|version| version == number))
                    .map(move |row| [kind, row[0]])
            });
            let same = named.collect();
            Version { number, same }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Registry;

    const SAMPLE: &str = "\
reference\t1.93.0\t-
version\t1.92.0\tevidence
version\t1.91.0\tevidence
cop\tStyle/A\t1.92.0 1.91.0
cop\tStyle/B\t1.92.0
lint\tStyle/C\t1.92.0
format\temacs\t1.92.0
";

    #[test]
    fn a_cop_holds_only_where_the_table_says_so() {
        let versions = read(SAMPLE);
        let [new, old] = &versions[..] else {
            panic!("{versions:?}");
        };
        let same = |version: &Version, cop| {
            let claims = [true, false].map(|corrections| version.has_same_cop(cop, corrections));
            (claims[0], claims[1])
        };
        assert_eq!(same(new, "Style/A"), (true, true));
        assert_eq!(same(old, "Style/A"), (true, true));
        assert_eq!(same(new, "Style/B"), (true, true));
        assert_eq!(same(old, "Style/B"), (false, false));
        assert_eq!(same(new, "Style/C"), (false, true));
        assert_eq!(same(old, "Style/C"), (false, false));
        assert_eq!(same(new, "Style/New"), (false, false));
        assert_eq!(same(new, "emacs"), (false, false));
        assert!(new.has_same_format("emacs") && !old.has_same_format("emacs"));
    }

    #[test]
    fn evidence_against_another_reference_counts_for_nothing() {
        let table = SAMPLE.replace("1.93.0", "1.94.0");
        assert!(read(Box::leak(table.into_boxed_str())).is_empty());
    }

    #[test]
    fn the_table_is_for_this_reference() {
        let hint = "run script/versions.py for each version, see docs/internal/rubocop-releases.md";
        assert!(!read(TABLE).is_empty(), "{hint}");
        let core = Registry::core();
        for [cop, versions] in rows(TABLE, "cop").chain(rows(TABLE, "lint")) {
            assert!(core.index(cop).is_some(), "{cop}: {hint}");
            for version in versions.split(' ') {
                assert!(Version::find(version).is_some(), "{cop} {version}: {hint}");
            }
        }
    }
}
