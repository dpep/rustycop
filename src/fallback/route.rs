//! Who runs which cop.

use super::facts::{Facts, View};
use super::interpret::Verdicts;
use crate::cli::lint::{Linter, SYNTAX, Target};
use crate::config::paths::basename;
use crate::config::{CopSet, Value};
use memchr::memmem;
use std::collections::{BTreeMap, BTreeSet};

pub(super) enum Route {
    Native,
    /// Why, in words.
    RuboCop(String),
}

/// The one place that decides who runs a cop, built in or the project's own.
/// `facts` has what RuboCop knows of the cop's code.
pub(super) fn route(cop: &str, linter: &dyn Linter, facts: &Facts) -> Route {
    if let Some(file) = facts.changed.get(cop) {
        Route::RuboCop(format!("changed by {file}"))
    } else if linter.has(cop) {
        Route::Native
    } else {
        Route::RuboCop("not in RustyCop".into())
    }
}

/// How the cops of a config are shared out.
pub(super) struct Shared {
    /// RuboCop's cops with the reason, by their index in our registry.
    theirs: BTreeMap<usize, (String, String)>,
    /// RuboCop's cops that our registry doesn't have.
    strangers: Vec<String>,
    /// Both know the same cops, so our registry can judge directives.
    pub(super) same_registry: bool,
    /// RuboCop reads the files with a parser that Ruby 3.3 and later don't use, so it may
    /// take what ours rejects, and it words errors its own way.
    pub(super) has_other_parser: bool,
    conflict: Option<String>,
    /// `AllCops/MigratedSchemaVersion`, up to which rubocop-rails silences all
    /// cops in migrations.
    migrated: Option<String>,
}

impl Shared {
    pub(super) fn new(cops: &CopSet, view: &View, facts: &Facts, linter: &dyn Linter) -> Self {
        let registry = cops.config.registry();
        let mut theirs = BTreeMap::new();
        for cop in cops.running().filter(|cop| view.enabled.contains(*cop)) {
            if let (Route::RuboCop(reason), Some(id)) =
                (route(cop, linter, facts), registry.index(cop))
            {
                theirs.insert(id, (cop.to_string(), reason));
            }
        }
        let strangers = view
            .enabled
            .iter()
            .filter(|cop| registry.index(cop).is_none());
        let strangers = strangers.cloned().collect();

        // A cop of a plugin for rustycop may have no counterpart in Ruby.
        let same_registry = facts
            .registry
            .iter()
            .all(|cop| registry.index(cop).is_some())
            && registry
                .names()
                .all(|cop| facts.registry.contains(cop) || linter.has(cop));
        let differs = |cop: &&str| {
            linter.has(cop)
                && *cop != SYNTAX
                && facts.registry.contains(*cop)
                && cops.is_enabled(cop) != view.enabled.contains(*cop)
        };
        let conflict = match facts.patched.first() {
            _ if cops.config.is_set("UseProjectIndex") => {
                Some("AllCops/UseProjectIndex is on, and only RuboCop has an index".into())
            }
            Some((name, file)) if file.is_empty() => Some(format!("project code adds to {name}")),
            Some((name, file)) => Some(format!("{file} changes {name}")),
            None => registry
                .names()
                .find(differs)
                .map(|cop| format!("the two disagree on whether {cop} is enabled")),
        };
        let has_rails = cops
            .config
            .extensions()
            .iter()
            .any(|e| e.name == "rubocop-rails");
        let migrated = cops.config.all_cops("MigratedSchemaVersion");
        let migrated = migrated.filter(|version| has_rails && version.is_truthy());
        Self {
            theirs,
            strangers,
            same_registry,
            has_other_parser: cops.config.target_ruby() < (3, 3),
            conflict,
            migrated: migrated.map(Value::to_string),
        }
    }

    pub(super) fn reasons(&self) -> impl Iterator<Item = (String, String)> {
        let strangers = self.strangers.iter();
        let strangers = strangers.map(|cop| (cop.clone(), "only RuboCop knows it".into()));
        self.theirs.values().cloned().chain(strangers)
    }

    /// Why RuboCop has to inspect all of the file, if the reason is known
    /// before either side has looked at it.
    pub(super) fn conflict(&self, path: &str) -> Option<&str> {
        if let Some(reason) = &self.conflict {
            return Some(reason);
        }
        let version = timestamp(basename(path)).zip(self.migrated.as_deref());
        version
            .is_some_and(|(version, migrated)| version <= migrated)
            .then_some("rubocop-rails skips them as applied migrations")
    }

    /// RuboCop's cops for a file, unless a directive has a say in that. Those
    /// that our registry doesn't have may be for any file.
    pub(super) fn known_cops(&self, target: &Target, bytes: &[u8]) -> Option<Vec<String>> {
        (!switches_cops_on(bytes)).then(|| self.usual_cops(target))
    }

    /// RuboCop's cops for a file, whatever its directives say.
    pub(super) fn usual_cops(&self, target: &Target) -> Vec<String> {
        let name = |cop: usize| self.theirs.get(&cop).map(|(name, _)| name.clone());
        let mask = target.cops.for_file(&target.path, &[]);
        let strangers = self.strangers.iter().cloned();
        mask.iter().filter_map(name).chain(strangers).collect()
    }

    /// RuboCop's cops that might run here as well.
    pub(super) fn candidates(&self, facts: &Facts) -> BTreeSet<String> {
        if self.conflict.is_some() {
            return BTreeSet::new();
        }
        let names = self.theirs.values().map(|(name, _)| name);
        let names = names.filter(|cop| !facts.changed.contains_key(*cop));
        names.cloned().collect()
    }

    /// Notes the cops that RuboCop has for nothing but what they find here.
    pub(super) fn runs_here(&mut self, verdicts: &Verdicts) {
        for (cop, reason) in self.theirs.values_mut() {
            if verdicts.allows(cop) {
                *reason = "it confirms what RustyCop finds with their Ruby code".into();
            }
        }
    }

    /// Whether RuboCop has cops to run on the file. Directives may switch on
    /// any but those left out by `--only`, which may all be `ours`, and RuboCop
    /// looks into that itself.
    pub(super) fn has_work(&self, target: &Target, bytes: &[u8], ours: bool) -> bool {
        if !self.strangers.is_empty() {
            return true;
        }
        let mask = || target.cops.for_file(&target.path, &[]);
        (!self.theirs.is_empty() && mask().iter().any(|cop| self.theirs.contains_key(&cop)))
            || (!ours && switches_cops_on(bytes))
    }
}

/// Whether the file may have a directive that switches cops on.
fn switches_cops_on(bytes: &[u8]) -> bool {
    let has = |word: &str| memmem::find(bytes, word.as_bytes()).is_some();
    has("rubocop") && ["enable", "push", "next"].into_iter().any(has)
}

/// Whether the cop may have something to say about the file.
pub(super) fn may_apply(target: &Target, cop: &str) -> bool {
    match target.cops.config.registry().index(cop) {
        Some(id) => target.cops.runs_on(id, &target.path),
        None => true,
    }
}

/// The first 14 digits in a row.
fn timestamp(name: &str) -> Option<&str> {
    let bytes = name.as_bytes();
    let at = bytes
        .windows(14)
        .position(|w| w.iter().all(u8::is_ascii_digit))?;
    Some(&name[at..at + 14])
}
