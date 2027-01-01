//! Handing a whole command to RuboCop.

use super::{ERROR, Stop};
use crate::config::{Env, locked_gems};
use std::io::Write;
use std::process::Command;

/// Runs RuboCop with the same arguments, because of `flag`. It reads
/// `.rubocop` and `RUBOCOP_OPTS` itself.
pub(super) fn run_instead(
    flag: &str,
    args: &[String],
    env: &Env,
    err: &mut dyn Write,
) -> Result<u8, Stop> {
    let is_bundled = locked_gems(env).is_some_and(|lock| lock.gems.contains_key("rubocop"));
    let words: &[&str] = match is_bundled {
        true => &["bundle", "exec", "rubocop"],
        false => &["rubocop"],
    };
    let shown = words.join(" ");
    writeln!(err, "rustycop: `{flag}` needs RuboCop; running `{shown}`.")?;
    let status = Command::new(words[0])
        .args(&words[1..])
        .args(args)
        .current_dir(&env.cwd)
        .envs(&env.vars)
        .status()
        .map_err(|error| Stop::Message(format!("Error: cannot run `{shown}`: {error}")))?;
    // Ended by a signal, it leaves no code.
    let code = status.code().and_then(|code| u8::try_from(code).ok());
    Ok(code.unwrap_or(ERROR))
}
