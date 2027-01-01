//! What RuboCop says of a project before it inspects files, and whether an
//! answer from an earlier run still holds.

use super::cache::Digest;
use super::wire;
use crate::config::glob::{dir_glob, entries};
use crate::config::paths::dirname;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// Whether the corrections of RuboCop's cops are safe, or `None` for a cop that
/// has none. Only the loaded class knows.
pub(crate) type Corrections = HashMap<String, Option<bool>>;

/// RuboCop's view of one config.
#[derive(Debug, Default)]
pub(super) struct View {
    pub(super) enabled: HashSet<String>,
    /// Cops whose answers depend on more than the file, with a checksum of it.
    pub(super) externals: BTreeMap<String, String>,
}

/// The `hello` file, read.
#[derive(Debug, Default)]
pub(super) struct Facts {
    pub(super) text: String,
    pub(super) version: String,
    /// In the order of the job's configs.
    pub(super) views: Vec<View>,
    /// Cops of ours that other code changed, and where.
    pub(super) changed: BTreeMap<String, String>,
    /// What other code changed for all cops, and where.
    pub(super) patched: Vec<(String, String)>,
    /// The files to inspect, when other code has a say in that.
    pub(super) targets: Option<Vec<String>>,
    pub(super) registry: HashSet<String>,
    pub(super) corrections: Corrections,
    /// Digest of the code behind the results.
    pub(super) code: String,
    /// Lines that `stamp` looks at again.
    inputs: Vec<Vec<String>>,
}

impl Facts {
    pub(super) fn read(text: String) -> Option<Self> {
        let mut facts = Self::default();
        let mut code = Digest::default();
        for line in text.lines() {
            let fields = wire::fields(line);
            match (fields[0].as_str(), &fields[1..]) {
                ("version", [version]) => facts.version = version.clone(),
                ("config", enabled) => facts.views.push(View {
                    enabled: enabled.iter().cloned().collect(),
                    externals: BTreeMap::new(),
                }),
                ("external", [cop, checksum @ ..]) => {
                    let checksum = checksum.first().cloned().unwrap_or_default();
                    let view = facts.views.last_mut()?;
                    view.externals.insert(cop.clone(), checksum);
                }
                ("ruby" | "gem", _) => {
                    code.add(line);
                }
                ("code" | "fixed", [path]) => {
                    code.add(path).add(content(path));
                    facts.inputs.push(fields);
                }
                ("depends", _) => facts.inputs.push(fields),
                ("changed", [cop, file]) => {
                    facts.changed.insert(cop.clone(), file.clone());
                }
                ("patched", [name, file]) => facts.patched.push((name.clone(), file.clone())),
                ("finder", []) => facts.targets = Some(Vec::new()),
                ("corrects", [cop, safe @ ..]) => {
                    let safe = safe.first().map(|safe| safe == "true");
                    facts.corrections.insert(cop.clone(), safe);
                }
                ("target", [path]) => facts.targets.as_mut()?.push(path.clone()),
                ("registry", names) => facts.registry = names.iter().cloned().collect(),
                _ => return None,
            }
        }
        facts.code = code.text();
        facts.text = text;
        (!facts.version.is_empty()).then_some(facts)
    }

    /// A digest of everything on disk that the answer came from. `None` if that
    /// can't be told. `listing` gives the files of the project.
    pub(super) fn stamp(&self, cwd: &str, listing: impl FnOnce() -> Vec<String>) -> Option<String> {
        let mut digest = Digest::default();
        digest.add(&self.code);
        let inside = format!("{cwd}/");
        let mut dirs = BTreeSet::new();
        for input in &self.inputs {
            let fields: Vec<&str> = input.iter().map(String::as_str).collect();
            match fields[..] {
                // Project code may load whatever lies next to it.
                ["code", path] if path.starts_with(&inside) => {
                    let mut dir = dirname(path);
                    while dir.len() > cwd.len() && dirs.insert(dir.to_string()) {
                        dir = dirname(dir);
                    }
                }
                ["code" | "fixed", _] => {}
                ["depends", "read", path] => {
                    digest.add(content(path));
                }
                ["depends", "glob", pattern, ..] => {
                    for path in dir_glob(pattern, cwd) {
                        digest.add(path);
                    }
                    digest.add([]);
                }
                ["depends", "unknown"] => return None,
                ["depends", _, path, _] => {
                    let is_dir = std::fs::metadata(path).ok().map(|meta| meta.is_dir());
                    digest.add(format!("{is_dir:?}"));
                }
                _ => return None,
            }
        }
        for dir in dirs {
            for name in entries(&dir) {
                digest.add(name);
            }
            digest.add([]);
        }
        if self.targets.is_some() {
            for path in listing() {
                digest.add(path);
            }
        }
        Some(digest.text())
    }
}

fn content(path: &str) -> Vec<u8> {
    std::fs::read(path).unwrap_or_default()
}
