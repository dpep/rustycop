//! What the hook remembers of a session between two calls: the files that Claude has
//! edited since the last check, with what was in them before, and what it was told.

use super::Edited;
use crate::config::Env;
use crate::fallback::default_cache_root;
use serde_json::{Value as Json, json};
use std::fs::{DirBuilder, OpenOptions};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{self, Write};
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Nobody says when a session is over for good.
const KEPT: Duration = Duration::from_secs(7 * 24 * 60 * 60);

pub(super) struct Session {
    dir: PathBuf,
}

impl Session {
    /// Subagents have the id of the session that they work for.
    pub(super) fn of(event: &Json, env: &Env) -> Option<Self> {
        let id = event["session_id"].as_str()?;
        let is_name = |c: char| c.is_ascii_alphanumeric() || c == '-';
        if id.is_empty() || !id.chars().all(is_name) {
            return None;
        }
        let root = default_cache_root(env)?;
        Some(Self {
            dir: Path::new(&root).join("rustycop_claude").join(id),
        })
    }

    /// Notes an edit. What was in the file before the first one is what counts.
    pub(super) fn note(&self, edited: &Edited) {
        let mut hasher = DefaultHasher::new();
        edited.path.hash(&mut hasher);
        let note = json!({
            "path": edited.path,
            "root": edited.root,
            "before": edited.before.as_deref(),
        });
        let name = format!("{:016x}.json", hasher.finish());
        // Without it a check at the end lacks this file, and this hook is no worse for it.
        let _ = self.create(&name, &note.to_string());
    }

    /// The files that were edited since this was last asked. A check that is cut off
    /// isn't repeated: the user may have had enough of it.
    pub(super) fn take_edits(&self) -> Vec<Edited> {
        let entries = std::fs::read_dir(&self.dir).into_iter().flatten().flatten();
        let notes = entries.map(|entry| entry.path());
        let notes = notes.filter(|path| path.extension().is_some_and(|e| e == "json"));
        let edits = notes.filter_map(|path| {
            let text = std::fs::read_to_string(&path);
            std::fs::remove_file(&path).ok()?;
            let note: Json = serde_json::from_str(&text.ok()?).ok()?;
            Some(Edited {
                path: note["path"].as_str()?.into(),
                root: note["root"].as_str()?.into(),
                before: note["before"].as_str().map(Into::into),
            })
        });
        let mut edits: Vec<Edited> = edits.collect();
        edits.sort_by(|a, b| a.path.cmp(&b.path));
        edits
    }

    /// Whether this is the first time that Claude would hear of `what`.
    pub(super) fn is_first(&self, what: &str) -> bool {
        self.create(what, "").is_ok()
    }

    /// Fails if it is there.
    fn create(&self, name: &str, text: &str) -> io::Result<()> {
        if !self.dir.exists() {
            self.forget_others();
            // It has the user's code.
            let mut dirs = DirBuilder::new();
            dirs.recursive(true).mode(0o700).create(&self.dir)?;
        }
        let new = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(self.dir.join(name));
        new?.write_all(text.as_bytes())
    }

    fn forget_others(&self) {
        let sessions = self.dir.parent().map(std::fs::read_dir);
        for session in sessions.into_iter().flatten().flatten().flatten() {
            let modified = session.metadata().and_then(|meta| meta.modified());
            let age = modified.ok().and_then(|modified| modified.elapsed().ok());
            if age.is_some_and(|age| age > KEPT) {
                let _ = std::fs::remove_dir_all(session.path());
            }
        }
    }
}
