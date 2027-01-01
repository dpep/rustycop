//! Built-in cops have nothing that a plugin's cops lack: they import from
//! `crate::plugin` and `crate::cops::support` only, and the
//! plugin API includes `support`. That they call nothing private is for the
//! compiler to say, see `plugin/cops.rs`.

use std::path::{Path, PathBuf};

const ALLOWED: [&str; 2] = ["crate::plugin", "crate::cops::support"];

/// Paths into the crate that `code` names and may not.
fn forbidden(code: &str, in_support: bool) -> Vec<String> {
    let mut found = Vec::new();
    for root in ["crate::", "super::"] {
        for (at, _) in code.match_indices(root) {
            // `missing_super::def` is a module's.
            if code[..at].ends_with(|c: char| c == '_' || c.is_alphanumeric()) {
                continue;
            }
            let path = &code[at..];
            let allowed = match root {
                "crate::" => ALLOWED.iter().any(|allowed| {
                    path.strip_prefix(allowed)
                        .is_some_and(|rest| !rest.starts_with(|c: char| c.is_alphanumeric()))
                }),
                // A module of tests inside the file.
                _ => {
                    let nested =
                        code[..at].ends_with("super::") || path.starts_with("super::super::");
                    path.starts_with("super::*") || (in_support && !nested)
                }
            };
            if !allowed {
                let end = path.find([';', '\n', '(', ' ']).unwrap_or(path.len());
                found.push(path[..end].to_string());
            }
        }
    }
    found
}

fn rust_files(dir: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path());
    let files = entries.flat_map(|path| match path.is_dir() {
        true => rust_files(&path),
        false => vec![path],
    });
    files.collect()
}

#[test]
fn cops_import_only_the_plugin_api() {
    let files = rust_files(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src/cops"));
    assert!(files.len() > 3);
    for file in files {
        let code = std::fs::read_to_string(&file).unwrap();
        let in_support = file.parent().is_some_and(|dir| dir.ends_with("support"));
        let found = forbidden(&code, in_support);
        assert!(found.is_empty(), "{}: {found:?}", file.display());
    }
}

#[test]
fn other_imports_are_noticed() {
    let code = "use crate::plugin::{Cop, Cx};\nuse crate::cops::support::util;\nuse super::*;\na_super::b()";
    assert!(forbidden(code, false).is_empty());
    for code in [
        "use crate::tree::Ast;",
        "use crate::{tree, plugin};",
        "use crate::plugins::X;",
        "crate::engine::run()",
        "use super::other_cop::helper;",
    ] {
        assert_eq!(forbidden(code, false).len(), 1, "{code}");
    }
    assert!(forbidden("use super::util::is_space;", true).is_empty());
    assert_eq!(forbidden("use super::super::style::x;", true).len(), 2);
}
