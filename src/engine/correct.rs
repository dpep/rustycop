//! One round of corrections, as RuboCop's `Team` makes them from what its cops
//! report.

use super::plan::ActiveCop;
use crate::cop::{Fixer, Found};
use crate::versions::gem_cops;
use rustc_hash::FxHashSet;
use std::collections::BTreeMap;
use std::sync::LazyLock;

/// Which corrections a run applies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Correcting {
    /// `-a`
    Safe,
    /// `-A`
    All,
}

/// What came of a file's corrections.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) enum Round {
    #[default]
    Unchanged,
    Corrected(String),
    /// Two offenses of this cop have fixes that don't go together.
    Conflict(String),
}

/// Makes the corrections, and marks their offenses. `cops` are in the order of
/// RuboCop's registry, which decides whose fix gives way.
pub(super) fn round(
    source: &str,
    cops: &[ActiveCop],
    found: &mut [Found],
    correcting: Correcting,
) -> Round {
    let mut by_cop: BTreeMap<usize, Fixer> = BTreeMap::new();
    for found in found {
        let Some(fix) = found
            .fix
            .as_ref()
            .filter(|_| cops[found.cop].applies_fixes(correcting))
        else {
            continue;
        };
        found.corrected = true;
        match by_cop.get_mut(&found.cop) {
            None => {
                by_cop.insert(found.cop, fix.clone());
            }
            Some(fixes) => {
                if fixes.absorb(fix.clone()).is_err() {
                    return Round::Conflict(cops[found.cop].name().to_string());
                }
            }
        }
    }
    let mut all: Option<Fixer> = None;
    let mut applied: Vec<&str> = Vec::new();
    for (cop, fixes) in by_cop {
        let name = &**cops[cop].name();
        if applied.iter().any(|other| are_incompatible(name, other)) {
            continue;
        }
        // One that conflicts still keeps others from correcting.
        applied.push(name);
        let Some(merged) = &all else {
            all = Some(fixes);
            continue;
        };
        let mut merged = merged.clone();
        if merged.absorb(fixes).is_ok() {
            all = Some(merged);
        }
    }
    all.map_or(Round::Unchanged, |all| Round::Corrected(all.apply(source)))
}

/// Each of RuboCop's cops with the others that it says it is incompatible with.
const INCOMPATIBLE: &str = include_str!("incompatible.tsv");

fn are_incompatible(cop: &str, other: &str) -> bool {
    static PAIRS: LazyLock<FxHashSet<(&str, &str)>> = LazyLock::new(|| {
        let lines = INCOMPATIBLE
            .lines()
            .filter_map(|line| line.split_once('\t'));
        let pairs = lines.flat_map(|(cop, others)| others.split('\t').map(move |o| (cop, o)));
        let gems = gem_cops().flat_map(|cop| cop.apart.into_iter().map(move |o| (cop.name, o)));
        pairs.chain(gems).collect()
    });
    PAIRS.contains(&(cop, other)) || PAIRS.contains(&(other, cop))
}

#[cfg(test)]
mod tests {
    use super::are_incompatible;

    #[test]
    fn cops_say_who_corrects_apart_from_whom() {
        let pairs = [
            ("Layout/EmptyLines", "Layout/ClassStructure"),
            ("RSpec/HooksBeforeExamples", "RSpec/ScatteredSetup"),
            ("Layout/ExtraSpacing", "RSpec/AlignLeftLetBrace"),
        ];
        for (a, b) in pairs {
            assert!(are_incompatible(a, b) && are_incompatible(b, a), "{a} {b}");
        }
        assert!(!are_incompatible("RSpec/Focus", "RSpec/ScatteredSetup"));
    }
}
