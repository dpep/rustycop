//! Handing a whole command to RuboCop.

use super::{ERROR, Files, Run, Stop, first_line_then};
use crate::config::{
    ConfigStore, Env, Gems, LoadError, LoadOptions, POINTER, Registry, find_ruby_cop,
    wrong_ruby_for_rubocop,
};
use crate::fallback::{Command, Project, how_to_install};
use std::cell::Cell;
use std::collections::{BTreeSet, HashMap};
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

/// RuboCop's options that inspect nothing.
const NO_FILES: &[&str] = &[
    "--init",
    "--list-enabled-cops-for",
    "--start-server",
    "--stop-server",
    "--restart-server",
    "--server-status",
];

/// Fails if the command inspects files with cops that exist only in Rust, which
/// RuboCop would leave out without a word.
pub(super) fn refuse_to_lose_cops(reason: &str, run: &Run<'_>) -> Result<(), Stop> {
    let options = &run.options;
    let is_question = options.list_target_files
        || options.docs.is_some()
        || options.show_docs_url.is_some()
        || options.explain.is_some()
        || options
            .needs_rubocop
            .as_deref()
            .is_some_and(|flag| NO_FILES.contains(&flag));
    let core = Registry::core();
    let plugins = run.linter.plugins();
    let cops = plugins.iter().flat_map(|plugin| &plugin.cops);
    let mut cops = cops.filter(|(cop, _)| core.index(cop).is_none());
    if is_question || cops.next().is_none() {
        return Ok(());
    }
    let (cops, known) = match lost_cops(run) {
        Ok(cops) => (cops, "are on here"),
        Err(_) => (without_gem(run), "may be on here, by config it has to read"),
    };
    if cops.is_empty() {
        return Ok(());
    }
    let cops: Vec<String> = cops.into_iter().collect();
    Err(Stop::Message(format!(
        "{}RuboCop lacks cops that {known}: {}.\nGive each a Ruby class, as in \
         docs/custom-cops.md, or go without them: `{} --ignore-unrecognized-cops`.",
        first_line_then(&format!("Error: {reason}"), ".", "\n"),
        cops.join(", "),
        Command::find(run.env).shown(),
    )))
}

/// Cops that are on for some file, and that no Ruby code in the config defines.
fn lost_cops(run: &Run<'_>) -> Result<BTreeSet<String>, LoadError> {
    let (env, options) = (run.env, &run.options);
    let rubocop = Command::find(env).other_version().is_some();
    let rubocop = rubocop.then(|| Gems::new(env).locked_release("rubocop", env));
    let load = LoadOptions {
        // RuboCop has the last word on those.
        ignore_unrecognized_cops: true,
        rubocop: rubocop.flatten(),
        ..options.load.clone()
    };
    let open = |load| {
        let config = options.config.as_deref();
        ConfigStore::new(env.clone(), load, config, options.force_default_config)
    };
    let mut theirs = open(load.clone())?;
    let mut ours = open(LoadOptions {
        plugins: run.linter.plugins(),
        ..load
    })?;
    let mut run = Run {
        options: options.clone(),
        style: run.style,
        stdin: None,
        env,
        linter: run.linter,
        version: None,
        has_started: Cell::new(false),
    };
    // RuboCop complains of a name that is wrong.
    let _ = run.qualify_cops(&*ours.for_cwd()?, &mut Vec::new());
    let mut selection = run.options.selection.clone();
    if let Some("-x" | "--fix-layout") = run.options.needs_rubocop.as_deref() {
        selection.only = Some(vec!["Layout".into()]);
    }
    let files = run.find_files(&mut ours)?;
    let mut project = Files {
        store: &mut ours,
        selection,
        paths: run.paths(),
        by_config: HashMap::new(),
    };
    let mut lost = BTreeSet::new();
    for file in files {
        let set = project.cops_for(&file)?;
        let config = theirs.for_file(&file)?;
        let cops = set.for_file(&file, &[]);
        let cops = set.names(&cops);
        let cops = cops.filter(|cop| config.registry().index(cop).is_none());
        lost.extend(cops.map(str::to_string));
    }
    Ok(lost)
}

/// Cops that the gem named as their plugin doesn't define, if there is one.
fn without_gem(run: &Run<'_>) -> BTreeSet<String> {
    let core = Registry::core();
    let mut gems = Gems::new(run.env);
    let mut lost = BTreeSet::new();
    for plugin in &*run.linter.plugins() {
        let gem = gems.find(&plugin.name, run.env).ok().flatten();
        let is_lost = |cop: &&String| {
            let in_gem = gem.as_ref().and_then(|gem| find_ruby_cop(&gem.dir, cop));
            core.index(cop).is_none() && in_gem.is_none()
        };
        let cops = plugin.cops.iter().map(|(cop, _)| cop);
        lost.extend(cops.filter(is_lost).cloned());
    }
    lost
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
