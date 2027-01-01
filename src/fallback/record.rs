//! A file's results as the cache keeps them.

use super::wire::{self, Block};
use crate::cli::lint::Offense;
use crate::cop::Allowed;
use std::collections::BTreeMap;
use std::sync::Arc;

/// RuboCop's part of a file.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Part {
    /// Every cop, in place of ours.
    Whole,
    /// The cops that are RuboCop's to run.
    Share,
    /// These cops only.
    Some(Vec<String>),
}

/// The results of most cops together, and apart from them those of each cop
/// that depends on more than the file. Such a cop goes stale by itself.
#[derive(Clone, Debug, Default)]
pub(super) struct Record {
    base: Option<Block>,
    externals: BTreeMap<String, External>,
}

#[derive(Clone, Debug, Default)]
struct External {
    checksum: String,
    offenses: Vec<Offense>,
    /// Of this cop only.
    allowed: Vec<(Arc<str>, Allowed)>,
}

impl Record {
    pub(super) fn read(text: &str) -> Option<Self> {
        let mut lines = text.lines();
        let base = Some(Block::read(&mut lines)?);
        let mut externals: Vec<(String, External)> = Vec::new();
        for line in lines {
            let fields = wire::fields(line);
            match (fields[0].as_str(), &fields[1..]) {
                ("external", [cop, checksum]) => {
                    let external = External {
                        checksum: checksum.clone(),
                        ..External::default()
                    };
                    externals.push((cop.clone(), external));
                }
                ("allows", [cop, note @ ..]) => {
                    wire::read_allowed(cop, note, &mut externals.last_mut()?.1.allowed)?;
                }
                (kind, rest) => {
                    wire::read_offense(kind, rest, &mut externals.last_mut()?.1.offenses)?;
                }
            }
        }
        Some(Self {
            base,
            externals: externals.into_iter().collect(),
        })
    }

    /// Nothing for a file that a cop failed on, as RuboCop does.
    pub(super) fn write(&self) -> Option<String> {
        let base = self.base.as_ref()?;
        if !base.errors.is_empty() || !base.warnings.is_empty() {
            return None;
        }
        let mut out = String::new();
        base.write(&mut out);
        for (cop, external) in &self.externals {
            wire::line(&mut out, ["external", cop, &external.checksum]);
            for offense in &external.offenses {
                wire::write_offense(&mut out, offense);
            }
            for (cop, allowed) in &external.allowed {
                wire::write_allowed(&mut out, cop, allowed);
            }
        }
        Some(out)
    }

    /// What is missing for these cops' checksums. `None` if nothing is.
    pub(super) fn missing<'a>(
        &self,
        part: &Part,
        externals: impl Iterator<Item = (&'a String, &'a String)>,
    ) -> Option<Part> {
        if self.base.is_none() {
            return Some(part.clone());
        }
        let stale = |(cop, checksum): &(&String, &String)| {
            self.externals
                .get(*cop)
                .is_none_or(|known| known.checksum != **checksum)
        };
        let stale: Vec<String> = externals
            .filter(stale)
            .map(|(cop, _)| cop.clone())
            .collect();
        (!stale.is_empty()).then_some(Part::Some(stale))
    }

    /// Whether this cop's results are from another checksum than the one now.
    pub(super) fn is_stale(&self, cop: &str, checksums: &BTreeMap<String, String>) -> bool {
        let known = self.externals.get(cop);
        known.is_some_and(|known| checksums.get(cop).is_some_and(|now| *now != known.checksum))
    }

    /// Takes in what RuboCop says now of `part`.
    pub(super) fn update(
        &mut self,
        part: &Part,
        block: Block,
        checksums: &BTreeMap<String, String>,
    ) {
        let cops: Vec<&String> = match part {
            Part::Whole => Vec::new(),
            Part::Share => checksums.keys().collect(),
            Part::Some(cops) => cops.iter().collect(),
        };
        let mut rest = block;
        for cop in cops {
            let offenses = std::mem::take(&mut rest.offenses);
            let (its, others) = offenses.into_iter().partition(|o| *o.cop == **cop);
            rest.offenses = others;
            let allowed = std::mem::take(&mut rest.allowed);
            let (allowed, others) = allowed.into_iter().partition(|(of, _)| **of == **cop);
            rest.allowed = others;
            let external = External {
                checksum: checksums.get(cop).cloned().unwrap_or_default(),
                offenses: its,
                allowed,
            };
            self.externals.insert(cop.clone(), external);
        }
        match (&mut self.base, part) {
            (Some(base), Part::Some(cops)) => {
                base.here.retain(|cop| !cops.contains(cop));
                base.idle.retain(|cop| !cops.contains(cop));
                base.errors.append(&mut rest.errors);
                base.warnings.append(&mut rest.warnings);
            }
            _ => self.base = Some(rest),
        }
    }

    /// The cops that ran in rustycop instead of RuboCop.
    pub(super) fn here(&self) -> &[String] {
        self.base.as_ref().map_or(&[], |base| &base.here)
    }

    pub(super) fn into_block(self) -> Option<Block> {
        let mut block = self.base?;
        for external in self.externals.into_values() {
            block.offenses.extend(external.offenses);
            block.allowed.extend(external.allowed);
        }
        Some(block)
    }
}
