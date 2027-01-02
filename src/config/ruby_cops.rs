//! Finds the cops a Ruby file defines by reading it, not running it. Enough to
//! know their names, so they are sent to RuboCop instead of being skipped.

use super::glob::dir_glob;
use super::paths::{basename, dirname, expand_from};
use std::collections::{BTreeSet, HashSet};

pub(crate) struct RubyCop {
    pub(crate) name: String,
    pub(crate) corrects: bool,
    /// Where its class is defined.
    pub(crate) file: String,
    pub(crate) line: usize,
}

/// Cops in `path` and the files it loads with `require_relative`.
pub(crate) fn scan(path: &str) -> Vec<RubyCop> {
    let mut cops = Vec::new();
    scan_file(path, &mut HashSet::new(), &mut cops);
    cops
}

/// Ways to define constants, or to load files that do, that the text may not show.
const DYNAMIC: [&str; 8] = [
    "require",
    "load",
    "autoload",
    "const_set",
    "eval",
    "instance_eval",
    "class_eval",
    "module_eval",
];

/// Every constant that running `path` might define, and more: those that it or
/// the files it loads with `require_relative` name. `None` if the text can't tell.
pub(crate) fn constants(path: &str) -> Option<BTreeSet<String>> {
    let (mut names, mut seen, mut files) =
        (BTreeSet::new(), HashSet::new(), vec![path.to_string()]);
    while let Some(path) = files.pop() {
        if !seen.insert(path.clone()) {
            continue;
        }
        let text = std::fs::read_to_string(&path).ok()?;
        for line in text.lines().map(str::trim_start) {
            if line.starts_with('#') {
                continue;
            }
            if let Some(target) = line.strip_prefix("require_relative") {
                let target = target.trim().trim_matches(['(', ')', ' ']);
                let quoted = |quote| target.strip_prefix(quote)?.strip_suffix(quote);
                let target: &str = quoted('\'').or_else(|| quoted('"'))?;
                if target.contains(['#', '"', '\'', '\\']) {
                    return None;
                }
                let file = expand_from(target, dirname(&path));
                files.push(format!("{}.rb", file.strip_suffix(".rb").unwrap_or(&file)));
                continue;
            }
            if [".send", ".__send__", ".public_send", "require_relative"]
                .iter()
                .any(|call| line.contains(call))
            {
                return None;
            }
            for word in line.split(|c: char| !c.is_alphanumeric() && c != '_') {
                if DYNAMIC.contains(&word) {
                    return None;
                }
                if word.starts_with(char::is_uppercase) {
                    names.insert(word.into());
                }
            }
        }
    }
    Some(names)
}

/// Cops of the gem in `dir` that its default config leaves out, given the names
/// it has. Only files that aren't named after one of those are read.
pub(crate) fn scan_gem(dir: &str, known: &[&str]) -> Vec<RubyCop> {
    let plain = |name: &str| name.replace('_', "").to_lowercase();
    let known: HashSet<String> = known
        .iter()
        .map(|name| plain(name.rsplit('/').next().unwrap_or(name)))
        .collect();
    let mut cops = Vec::new();
    let mut seen = HashSet::new();
    for path in dir_glob(&format!("{dir}/lib/rubocop/cop/**/*.rb"), "/") {
        let stem = basename(&path).trim_end_matches(".rb");
        if !known.contains(&plain(stem)) {
            scan_file(&path, &mut seen, &mut cops);
        }
    }
    cops
}

/// The cop `name` of `origin`, a file or a gem's directory.
pub(crate) fn find(origin: &str, name: &str) -> Option<RubyCop> {
    let pick = |cops: Vec<RubyCop>| cops.into_iter().find(|cop| cop.name == name);
    if origin.ends_with(".rb") {
        return pick(scan(origin));
    }
    let stem = |name: &str| name.replace('_', "").to_lowercase();
    let base = stem(name.rsplit('/').next().unwrap_or(name));
    let mut files = dir_glob(&format!("{origin}/lib/**/*.rb"), "/");
    // The file named after it is nearly always the one.
    files.sort_by_key(|path| stem(basename(path).trim_end_matches(".rb")) != base);
    files.iter().find_map(|path| {
        let mut cops = Vec::new();
        scan_file(path, &mut HashSet::new(), &mut cops);
        pick(cops)
    })
}

fn scan_file(path: &str, seen: &mut HashSet<String>, cops: &mut Vec<RubyCop>) {
    if !seen.insert(path.into()) {
        return;
    }
    let Ok(bytes) = std::fs::read(path) else {
        return;
    };
    let text = String::from_utf8_lossy(&bytes);
    // Open modules and classes, by the indentation they were opened at.
    let mut nesting: Vec<(usize, String)> = Vec::new();
    for (number, line) in text.lines().enumerate() {
        let body = line.trim_start();
        let indent = line.len() - body.len();
        if let Some(target) = body.strip_prefix("require_relative") {
            let target = target.trim_matches([' ', '(', ')', '\'', '"']);
            if !target.contains(['#', '$', '"', '\'']) {
                let file = expand_from(target, dirname(path));
                let file = file.strip_suffix(".rb").unwrap_or(&file);
                scan_file(&format!("{file}.rb"), seen, cops);
            }
            continue;
        }
        if body.starts_with("extend AutoCorrector")
            || body.starts_with("extend RuboCop::Cop::AutoCorrector")
        {
            if let Some(cop) = cops.last_mut() {
                cop.corrects = true;
            }
            continue;
        }
        let Some(rest) = body
            .strip_prefix("module ")
            .or_else(|| body.strip_prefix("class "))
        else {
            continue;
        };
        let (name, parent) = match rest.split_once('<') {
            Some((name, parent)) => (name.trim(), Some(parent)),
            None => (rest.split([' ', ';', '#']).next().unwrap_or(rest), None),
        };
        if !name.starts_with(|c: char| c.is_ascii_uppercase() || c == ':') {
            continue;
        }
        while nesting.last().is_some_and(|(open, _)| *open >= indent) {
            nesting.pop();
        }
        nesting.push((indent, name.trim_start_matches("::").into()));
        let parent = parent.and_then(|parent| parent.trim_start().split([' ', ';']).next());
        let is_cop = parent.is_some_and(|parent| {
            let last = parent.rsplit("::").next().unwrap_or(parent);
            last.ends_with("Base") || last.ends_with("Cop") || parent.contains("RuboCop::Cop::")
        });
        if is_cop && let Some(name) = cop_name(&nesting) {
            cops.push(RubyCop {
                name,
                corrects: false,
                file: path.into(),
                line: number + 1,
            });
        }
    }
}

/// `Badge.for`: `RuboCop::Cop::Style::Foo` is `Style/Foo`.
fn cop_name(nesting: &[(usize, String)]) -> Option<String> {
    let full: Vec<&str> = nesting
        .iter()
        .flat_map(|(_, name)| name.split("::"))
        .collect();
    let name = match full.len() {
        0 | 1 => return None,
        2 | 3 => full[full.len() - 2..].join("/"),
        _ => full[2..].join("/"),
    };
    let base = full[full.len() - 1];
    (base != "Base" && base != "Cop").then_some(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_cops_as_rubocop_does() {
        let dir = std::env::temp_dir().join(format!("rustycop-scan-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let main = dir.join("main.rb");
        std::fs::write(
            &main,
            "require_relative 'other'\nmodule RuboCop\n  module Cop\n    module Acme\n      class NoSleep < Base\n        extend AutoCorrector\n      end\n\n      class Helper\n      end\n    end\n  end\nend\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("other.rb"),
            "class RuboCop::Cop::Acme::Deep::One < ::RuboCop::Cop::Base; end\n",
        )
        .unwrap();
        let found: Vec<_> = scan(main.to_str().unwrap())
            .into_iter()
            .map(|cop| (cop.name, cop.corrects))
            .collect();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(
            found,
            [
                ("Acme/Deep/One".to_string(), false),
                ("Acme/NoSleep".to_string(), true)
            ]
        );
    }
}
