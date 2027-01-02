//! `--changed`: the files that differ from a git revision, by asking git.

use super::Stop;
use crate::config::{Env, paths::expand_from};
use std::collections::HashSet;
use std::io;
use std::process::{Command, Stdio};

const HEAD: &str = "HEAD";

/// What the option's values stand for: a path to lint, and the revision. `--changed lib`
/// means the path, as RuboCop has it.
pub(super) fn read_values(
    values: &[Option<String>],
    env: &Env,
) -> Result<(Option<String>, String), Stop> {
    let (mut path, mut revision) = (None, HEAD.to_string());
    for value in values {
        revision = HEAD.into();
        let Some(value) = value else {
            continue;
        };
        if value.is_empty() || !std::path::Path::new(&env.expand(value)).exists() {
            revision = value.clone();
        } else if is_revision(value, env) {
            return Err(Stop::Message(format!(
                "--changed got `{value}`, which is both a path and a git revision. Write `./{value}` \
                 for the path, or `--changed={value}^0` for the revision."
            )));
        } else {
            path = Some(value.clone());
        }
    }
    Ok((path, revision))
}

/// Absolute paths of the files that were added or modified since, untracked ones included.
pub(super) fn files(revision: &str, env: &Env) -> Result<HashSet<String>, Stop> {
    let root = git(&["rev-parse", "--show-toplevel"], env)?;
    let root = root.strip_suffix('\n').unwrap_or(&root);
    let modified = |revision: &str| {
        // With `diff.relative`, paths would start at the working directory.
        let args = ["-c", "diff.relative=false", "diff", "--name-only"];
        git(
            &[&args[..], &["--diff-filter=d", "-z", revision]].concat(),
            env,
        )
    };
    let modified = match modified(revision) {
        // Before the first commit, everything in the index is new.
        Err(_) if revision == HEAD && !is_revision(HEAD, env) => {
            modified(git(&["hash-object", "-t", "tree", "--stdin"], env)?.trim_end())?
        }
        result => result?,
    };
    let untracked = [
        "ls-files",
        "--others",
        "--exclude-standard",
        "--full-name",
        "-z",
        "--",
        ":/",
    ];
    let untracked = git(&untracked, env)?;
    let paths = modified.split('\0').chain(untracked.split('\0'));
    let paths = paths.filter(|path| !path.is_empty());
    Ok(paths.map(|path| expand_from(path, root)).collect())
}

fn is_revision(name: &str, env: &Env) -> bool {
    let commit = format!("{name}^{{commit}}");
    git(&["rev-parse", "--verify", "--quiet", &commit], env).is_ok()
}

fn git(args: &[&str], env: &Env) -> Result<String, Stop> {
    let fail = |message: &str| Stop::Message(format!("Error: {message}"));
    let mut git = Command::new("git");
    git.args(args).current_dir(&env.cwd).envs(&env.vars);
    let output = git
        .stdin(Stdio::null())
        .output()
        .map_err(|error| match error.kind() {
            io::ErrorKind::NotFound => {
                fail("--changed requires git to be installed and on your PATH.")
            }
            _ => fail(&format!("--changed could not start git: {error}")),
        })?;
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
    }
    let message = String::from_utf8_lossy(&output.stderr);
    let message = match message.trim() {
        "" => "git failed with no output on standard error.",
        message => message,
    };
    Err(fail(&format!(
        "--changed could not ask git which files changed: {message}"
    )))
}
