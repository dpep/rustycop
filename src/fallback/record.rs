//! A file's results as the cache keeps them.

use super::wire::{self, Block};
use crate::cli::lint::Offense;
use std::collections::BTreeMap;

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
    /// Checksum and offenses.
    externals: BTreeMap<String, (String, Vec<Offense>)>,
}

impl Record {
    pub(super) fn read(text: &str) -> Option<Self> {
        let mut lines = text.lines();
        let base = Some(Block::read(&mut lines)?);
        let mut externals: Vec<(String, (String, Vec<Offense>))> = Vec::new();
        for line in lines {
            let fields = wire::fields(line);
            match (fields[0].as_str(), &fields[1..]) {
                ("external", [cop, checksum]) => {
                    externals.push((cop.clone(), (checksum.clone(), Vec::new())));
                }
                (kind, rest) => wire::read_offense(kind, rest, &mut externals.last_mut()?.1.1)?,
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
        for (cop, (checksum, offenses)) in &self.externals {
            wire::line(&mut out, ["external", cop, checksum]);
            for offense in offenses {
                wire::write_offense(&mut out, offense);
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
                .is_none_or(|(known, _)| known != *checksum)
        };
        let stale: Vec<String> = externals
            .filter(stale)
            .map(|(cop, _)| cop.clone())
            .collect();
        (!stale.is_empty()).then_some(Part::Some(stale))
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
            let checksum = checksums.get(cop).cloned().unwrap_or_default();
            self.externals.insert(cop.clone(), (checksum, its));
        }
        match (&mut self.base, part) {
            (Some(base), Part::Some(_)) => {
                base.errors.append(&mut rest.errors);
                base.warnings.append(&mut rest.warnings);
            }
            _ => self.base = Some(rest),
        }
    }

    pub(super) fn into_block(self) -> Option<Block> {
        let mut block = self.base?;
        for (_, (_, offenses)) in self.externals {
            block.offenses.extend(offenses);
        }
        Some(block)
    }
}
