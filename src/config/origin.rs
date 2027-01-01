//! Which file and line decides a setting. Files are read again for it, so that
//! a run that doesn't ask pays nothing.

use super::paths::Env;
use super::yaml;
use std::collections::BTreeMap;

/// A line to add to RuboCop's words for a problem: where it is, and what to do
/// if that isn't clear.
pub(crate) const POINTER: &str = "\n  --> ";

/// The text of a config file, which has been loaded before.
fn read(path: &str) -> String {
    let bytes = std::fs::read(path).unwrap_or_default();
    String::from_utf8_lossy(&bytes).into_owned()
}

/// Where `file` or a file that it inherits from has a section, and the key in
/// it, as `POINTER` and the place. Empty if none has.
pub(super) fn pointer(
    parents: &BTreeMap<String, Vec<String>>,
    env: &Env,
    file: &str,
    section: &str,
    key: &str,
) -> String {
    let base = |name: &str| name.rsplit('/').next().map(str::to_string);
    let sections = yaml::lines(&read(file)).keys;
    let found = sections.get(section).or_else(|| {
        // Config may leave out the department, or have a wrong one.
        let mut names = sections.iter();
        let same = names.find(|(name, _)| base(name) == base(section) && section.contains('/'));
        Some(same?.1)
    });
    let line = found.and_then(|lines| match key {
        "" => Some(lines.line),
        key => Some(lines.keys.get(key)?.line),
    });
    if let Some(line) = line {
        return format!("{POINTER}{}:{line}", env.smart(file));
    }
    let mut parents_of = parents.get(file).into_iter().flatten().rev();
    let found = parents_of.find_map(|parent| {
        let found = pointer(parents, env, parent, section, key);
        (!found.is_empty()).then_some(found)
    });
    found.unwrap_or_default()
}

/// RuboCop's words alone, for comparing them.
#[cfg(test)]
pub(crate) fn without_pointers(text: &str) -> String {
    let mark = &POINTER[1..];
    let is_ours =
        |line: &&str| line.starts_with(mark) || line.starts_with(&format!("stderr {mark}"));
    let lines = text.split('\n').filter(|line| !is_ours(line));
    lines.collect::<Vec<_>>().join("\n")
}
