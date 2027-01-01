//! Handing a whole command to RuboCop.

use super::{ERROR, Stop, first_line_then};
use crate::config::{Env, POINTER, wrong_ruby_for_rubocop};
use crate::fallback::{Command, how_to_install};
use std::io::Write;
use std::process::Stdio;

/// Options that RuboCop reads in another way, or not at all.
const OURS: &[&str] = &["--profile", "--no-fallback"];

/// `--docs`, which may be shortened, is ours for `--show-docs-url`.
fn in_rubocops_words(arg: &str) -> String {
    let (name, value) = match arg.split_once('=') {
        Some((name, value)) => (name, format!("={value}")),
        None => (arg, String::new()),
    };
    match name {
        "--do" | "--doc" | "--docs" => format!("--show-docs-url{value}"),
        _ => arg.into(),
    }
}

/// Runs RuboCop with the same arguments, and says why. It reads `.rubocop` and
/// `RUBOCOP_OPTS` itself. `source` is what was on stdin, if we have read it.
pub(super) fn run_instead(
    reason: &str,
    args: &[String],
    env: &Env,
    source: Option<&[u8]>,
    err: &mut dyn Write,
) -> Result<u8, Stop> {
    let command = Command::find(env);
    let shown = command.shown();
    let notice = first_line_then(reason, &format!("; running `{shown}`."), "\n");
    write!(err, "rustycop: {notice}")?;
    // Said now, as Bundler fails with a backtrace that doesn't mention it.
    if command.words[0] == "bundle"
        && !reason.contains("wrong Ruby")
        && let Some(why) = wrong_ruby_for_rubocop(env)
    {
        writeln!(err, "{}{why}", &POINTER[1..])?;
    }
    let mut process = command.process(env);
    let args = args.iter().filter(|arg| !OURS.contains(&arg.as_str()));
    process.args(args.map(|arg| in_rubocops_words(arg)));
    if source.is_some() {
        process.stdin(Stdio::piped());
    }
    let mut run = || {
        let mut process = process.spawn()?;
        if let (Some(mut stdin), Some(source)) = (process.stdin.take(), source) {
            // It may end without reading it.
            let _ = stdin.write_all(source);
        }
        process.wait()
    };
    let status = run().map_err(|error| {
        let help = how_to_install();
        Stop::Message(format!("Error: cannot run `{shown}`: {error}.\n{help}"))
    })?;
    // Ended by a signal, it leaves no code.
    let code = status.code().and_then(|code| u8::try_from(code).ok());
    Ok(code.unwrap_or(ERROR))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rubocop_gets_its_own_spelling_of_docs() {
        for (ours, theirs) in [
            ("--docs", "--show-docs-url"),
            ("--doc=A/B", "--show-docs-url=A/B"),
            ("--display-time", "--display-time"),
        ] {
            assert_eq!(in_rubocops_words(ours), theirs);
        }
    }
}
