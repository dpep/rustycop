//! What RuboCop says of a project before it inspects files, and whether an
//! answer from an earlier run still holds.

use super::cache::Digest;
use super::wire;
use crate::config::glob::{dir_glob, entries};
use crate::config::paths::dirname;
use crate::rubycop::{Loaded, Module, Written};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// Whether the corrections of RuboCop's cops are safe, or `None` for a cop that
/// has none. Only the loaded class knows.
pub(crate) type Corrections = HashMap<String, Option<bool>>;

/// RuboCop's view of one config.
#[derive(Debug, Default)]
pub(super) struct View {
    pub(super) enabled: HashSet<String>,
    /// Gems that the project has to have locked in some version, for some cop to run.
    pub(super) needs: Vec<String>,
    /// Cops whose answers depend on more than the file, with a checksum of it.
    pub(super) externals: BTreeMap<String, String>,
}

/// Lines that say what the loaded code is like, which are read on demand.
const CLASSES: [&str; 8] = [
    "callbacks",
    "source",
    "class",
    "module",
    "extended",
    "method",
    "function",
    "added",
];

/// The `hello` file, read.
#[derive(Debug, Default)]
pub(super) struct Facts {
    pub(super) text: String,
    pub(super) version: String,
    /// In the order of the job's configs.
    pub(super) views: Vec<View>,
    /// Cops of ours that other code changed, and where.
    pub(super) changed: BTreeMap<String, String>,
    /// What our reading of the config got wrong, for another version: cops, or
    /// other sections.
    pub(super) misread: Vec<String>,
    /// What RuboCop printed while it loaded.
    pub(super) notice: String,
    /// What other code changed for all cops, and where.
    pub(super) patched: Vec<(String, String)>,
    /// The files to inspect, when other code has a say in that.
    pub(super) targets: Option<Vec<String>>,
    /// For another version: the place of each target's config among `views`, and
    /// our cops that the config keeps from the file.
    pub(super) places: HashMap<String, Vec<String>>,
    pub(super) registry: HashSet<String>,
    pub(super) corrections: Corrections,
    /// Cops that may find something else while they correct.
    pub(super) moody: BTreeSet<String>,
    /// Cops that RuboCop does not call for a file with a syntax error.
    pub(super) need_syntax: BTreeSet<String>,
    /// Options with which it still inspects files in parallel.
    pub(super) parallel_with: Option<Vec<String>>,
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
            let kind = line.split('\t').next().unwrap_or_default();
            if CLASSES.contains(&kind) {
                continue;
            }
            let fields = wire::fields(line);
            match (fields[0].as_str(), &fields[1..]) {
                ("version", [version]) => facts.version = version.clone(),
                ("config", enabled) => facts.views.push(View {
                    enabled: enabled.iter().cloned().collect(),
                    ..View::default()
                }),
                ("needs", gems) => facts.views.last_mut()?.needs = gems.to_vec(),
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
                ("moody", [cop]) => {
                    facts.moody.insert(cop.clone());
                }
                ("target", [path, place @ ..]) => {
                    facts.targets.as_mut()?.push(path.clone());
                    if !place.is_empty() {
                        facts.places.insert(path.clone(), place.into());
                    }
                }
                ("need_syntax", cops) => facts.need_syntax.extend(cops.iter().cloned()),
                ("constant", [_, _, ..]) => {
                    code.add(line);
                }
                ("parallel_with", keys) => facts.parallel_with = Some(keys.into()),
                ("misread", [name]) => facts.misread.push(name.clone()),
                ("notice", [text]) => facts.notice.clone_from(text),
                ("registry", names) => facts.registry = names.iter().cloned().collect(),
                _ => return None,
            }
        }
        facts.code = code.text();
        facts.text = text;
        (!facts.version.is_empty()).then_some(facts)
    }

    /// Cops with all methods of theirs that RuboCop may call while it inspects a
    /// file, and the calls that they are restricted to, if they are.
    pub(super) fn callbacks(&self) -> impl Iterator<Item = (String, Vec<String>, Vec<String>)> {
        let lines = self.text.lines();
        let lines = lines.filter(|line| line.starts_with("callbacks\t"));
        lines.filter_map(|line| {
            let mut fields = wire::fields(line).into_iter().skip(1);
            let (cop, callbacks) = (fields.next()?, fields.next()?);
            let callbacks = callbacks.split_whitespace().map(str::to_owned);
            Some((cop, callbacks.collect(), fields.collect()))
        })
    }

    /// What Ruby says of the cops' code.
    pub(super) fn loaded(&self) -> Loaded {
        let mut loaded = Loaded {
            version: self.version.clone(),
            ..Loaded::default()
        };
        let mut module = (String::new(), Module::default());
        for line in self.text.lines() {
            let mut fields = wire::fields(line).into_iter();
            let kind = fields.next().unwrap_or_default();
            let is_code =
                CLASSES.contains(&&*kind) || matches!(&*kind, "code" | "fixed" | "constant");
            if !is_code || kind == "callbacks" {
                continue;
            }
            let Some(first) = fields.next() else { continue };
            let mut written = |into: &mut Vec<Written>| {
                if let (Some(file), Some(line)) = (fields.next(), fields.next()) {
                    let line = line.parse().unwrap_or_default();
                    let name = first.clone();
                    into.push(Written { name, file, line });
                }
            };
            match &*kind {
                "source" => loaded.sources.push(first),
                "constant" => loaded.constants.push((first, fields.collect())),
                "code" | "fixed" => loaded.files.push(first),
                "class" => {
                    loaded.classes.insert(first, fields.next());
                }
                "added" => loaded
                    .added
                    .push((first, fields.next().unwrap_or_default())),
                "module" => {
                    let next = Module {
                        above: fields.collect(),
                        ..Module::default()
                    };
                    let (name, last) = std::mem::replace(&mut module, (first, next));
                    loaded.modules.insert(name, last);
                }
                "extended" => module.1.extended = fields.collect(),
                "method" => written(&mut module.1.methods),
                _ => written(&mut module.1.functions),
            }
        }
        loaded.modules.insert(module.0, module.1);
        loaded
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
