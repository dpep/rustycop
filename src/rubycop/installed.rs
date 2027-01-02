//! The cops of an installed RuboCop and its plugins.

use super::{Found, Library, found};
use std::path::{Path, PathBuf};

/// Where RuboCop has what cops share, below `lib/rubocop/cop`. Everything else
/// with a directory is a department.
const SHARED: [&str; 5] = ["mixin", "correctors", "utils", "variable_force", "legacy"];

/// Reads the cops below `lib/rubocop/cop` of RuboCop's directory and those of
/// its plugins, with all that they share.
/// rubocop-ast goes with the plugins: its nodes have methods that cops use.
///
/// # Errors
/// When a file can't be read.
pub fn read_installed(rubocop: &Path, plugins: &[&Path]) -> std::io::Result<Vec<Found>> {
    let (mut cops, mut others) = (Vec::new(), Vec::new());
    for (gem, dir) in std::iter::once(&rubocop).chain(plugins).enumerate() {
        rubocops_files(dir, gem == 0, &mut cops, &mut others)?;
    }
    let (cops, others) = (contents(cops)?, contents(others)?);
    let mut library = Library::read(&borrowed(&cops), &borrowed(&others));
    library.is_rubocop = true;
    Ok(found(&library))
}

/// Adds the paths of files with cops, and of those with what cops use, of RuboCop
/// or a plugin.
pub(super) fn rubocops_files(
    dir: &Path,
    is_rubocop: bool,
    cops: &mut Vec<String>,
    others: &mut Vec<String>,
) -> std::io::Result<()> {
    let mut paths = Vec::new();
    ruby_files(&dir.join("lib/rubocop"), &mut paths)?;
    paths.sort();
    for path in paths {
        let within = path.strip_prefix(dir.join("lib/rubocop")).unwrap_or(&path);
        let parts: Vec<_> = within.iter().filter_map(|part| part.to_str()).collect();
        let is_cop = match parts[..] {
            // The parser gem's classes, which are ours.
            ["ast", "vendor", ..] => continue,
            ["cop", "internal_affairs" | "generator", ..] => continue,
            ["cop", department, ..] if SHARED.contains(&department) => false,
            // Some departments have others in them, and helpers.
            ["cop", _, _, ..] => true,
            ["cop", "util.rb" | "exclude_limit.rb" | "base.rb"] => false,
            // RuboCop itself, which runs cops and isn't used by them.
            _ if is_rubocop => continue,
            _ => false,
        };
        let name = path.to_string_lossy().into_owned();
        if is_cop { &mut *cops } else { &mut *others }.push(name);
    }
    Ok(())
}

/// The files, as path and code.
pub(super) fn contents(paths: Vec<String>) -> std::io::Result<Vec<(String, String)>> {
    let read = |path: String| match std::fs::read_to_string(&path) {
        Ok(code) => Ok((path, code)),
        Err(error) => Err(std::io::Error::new(
            error.kind(),
            format!("{path}: {error}"),
        )),
    };
    paths.into_iter().map(read).collect()
}

pub(super) fn borrowed(files: &[(String, String)]) -> Vec<(&str, &str)> {
    files
        .iter()
        .map(|(path, code)| (&**path, &**code))
        .collect()
}

fn ruby_files(dir: &Path, into: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            ruby_files(&path, into)?;
        } else if path.extension().is_some_and(|extension| extension == "rb") {
            into.push(path);
        }
    }
    Ok(())
}
