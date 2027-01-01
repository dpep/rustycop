//! Adapted from RuboCop's `lint/script_permission.rb` (MIT, Copyright (c) Bozhidar
//! Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests};
use std::path::Path;

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/ScriptPermission", |_| Ok(ScriptPermission))
}

struct ScriptPermission;

impl Cop for ScriptPermission {
    fn interests(&self) -> Interests {
        Interests::new()
    }

    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        let Some(comment) = cx.comments().first() else {
            return;
        };
        if !cx.source().text().starts_with("#!") {
            return;
        }
        let path = Path::new(cx.path());
        match permission(path) {
            Permission::Everybody => {}
            Permission::Some => cx.hand_over("who runs it decides whether the file is executable"),
            Permission::Nobody => {
                let file = path.file_name().unwrap_or_default().to_string_lossy();
                let message = format!("Script file {file} doesn't have execute permission.");
                cx.offense(*comment, message);
            }
        }
    }
}

/// Who may execute a file.
enum Permission {
    Everybody,
    Some,
    Nobody,
}

/// A file that isn't there is fine, and so are all files where they have no such
/// permission.
fn permission(path: &Path) -> Permission {
    #[cfg(unix)]
    if let Ok(metadata) = path.metadata() {
        use std::os::unix::fs::PermissionsExt;
        return match metadata.permissions().mode() & 0o111 {
            0o111 => Permission::Everybody,
            0 => Permission::Nobody,
            _ => Permission::Some,
        };
    }
    let _ = path;
    Permission::Everybody
}
