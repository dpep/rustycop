//! What a run says besides its results.

use super::Io;
use super::args::Options;
use super::lint::FileReport;
use super::not_corrected;
use super::style::Style;
use super::{RUBOCOP_VERSION, format::count};
use crate::config::{Config, Env, department_of, locked_gems};
use crate::engine::{Correcting, PANICKED};
use crate::fallback::{Summary, TakenOver};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Write};
use std::sync::Arc;

const VERSION: &str = env!("CARGO_PKG_VERSION");

const PENDING: &str = "\
The following cops were added to RuboCop, but are not configured. Please set Enabled to either \
`true` or `false` in your `.rubocop.yml` file.

Please also note that you can opt-in to new cops by default by adding this to your config:
  AllCops:
    NewCops: enable
";

pub(super) fn pending_cops(config: &Config, style: Style, err: &mut dyn Write) -> io::Result<()> {
    let cops = config.undecided_cops();
    if cops.is_empty() {
        return Ok(());
    }
    // `warn` adds a newline only where the text has none at its end.
    let banner = style.yellow(PENDING);
    writeln!(err, "{}", banner.strip_suffix('\n').unwrap_or(&banner))?;
    for (cop, version) in cops {
        let name = format!("{cop}: # new in {version}");
        writeln!(err, "{}", style.yellow(&name))?;
        writeln!(err, "{}", style.yellow("  Enabled: true"))?;
    }
    let more = "For more information: https://docs.rubocop.org/rubocop/versioning.html";
    writeln!(err, "{}", style.yellow(more))
}

pub(super) fn version(out: &mut dyn Write) -> io::Result<()> {
    writeln!(
        out,
        "rustycop {VERSION} (compatible with RuboCop {RUBOCOP_VERSION})"
    )
}

pub(super) fn verbose_version(config: &Config, out: &mut dyn Write) -> io::Result<()> {
    let (major, minor) = config.target_ruby();
    writeln!(
        out,
        "rustycop {VERSION} (compatible with RuboCop {RUBOCOP_VERSION}, analyzing as Ruby \
         {major}.{minor})"
    )?;
    for extension in config.extensions() {
        if let Some(version) = &extension.version {
            writeln!(out, "  - {} {version}", extension.name)?;
        }
    }
    Ok(())
}

/// Cops that config asks for and nobody ran, or not on so many `files`.
pub(super) fn not_run(
    cops: &BTreeSet<String>,
    files: Option<usize>,
    err: &mut dyn Write,
) -> io::Result<()> {
    if cops.is_empty() {
        return Ok(());
    }
    let mut departments: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for cop in cops {
        let name = cop.rsplit('/').next().unwrap_or(cop);
        let department = department_of(cop).unwrap_or_default();
        departments.entry(department).or_default().push(name);
    }
    let (were, them) = match cops.len() {
        1 => ("was", "it"),
        _ => ("were", "them"),
    };
    let cops = count(cops.len(), "cop");
    match files {
        Some(files) => {
            let up_to = if files > 1 { "up to " } else { "" };
            let files = count(files, "file");
            writeln!(
                err,
                "\n{cops} {were} not run on {up_to}{files}, as that takes RuboCop:"
            )?
        }
        None => writeln!(
            err,
            "\n{cops} {were} not run, because only RuboCop has {them}:"
        )?,
    }
    for (department, names) in departments {
        writeln!(err, "  {department}: {}", names.join(", "))?;
    }
    writeln!(err, "Leave out --no-fallback to have RuboCop run {them}.")
}

/// Cops that we have read from their Ruby code, and that found something.
pub(super) fn unconfirmed(cops: &BTreeSet<String>, err: &mut dyn Write) -> io::Result<()> {
    if cops.is_empty() {
        return Ok(());
    }
    let cops = cops.iter().map(String::as_str).collect::<Vec<_>>();
    writeln!(
        err,
        "\nNot confirmed by RuboCop, as --no-fallback keeps it from running: what was found by {}.",
        cops.join(", ")
    )
}

/// What we need RuboCop for.
pub(super) fn purpose(lacking: &BTreeSet<String>) -> String {
    match lacking.len() {
        0 => "the Ruby code that config loads needs RuboCop".into(),
        1 => "1 enabled cop needs RuboCop".into(),
        cops => format!("{cops} enabled cops need RuboCop"),
    }
}

/// Ruby code that `--no-fallback` left out.
pub(super) fn not_loaded(config: &Config, err: &mut dyn Write) -> io::Result<()> {
    let names: Vec<&str> = config
        .extensions()
        .iter()
        .map(|e| e.name.as_str())
        .collect();
    writeln!(
        err,
        "\nNot loaded, as --no-fallback keeps Ruby from running: {}. Cops and files that only this \
         code knows of are missing above.",
        names.join(", ")
    )
}

/// Whether nobody expects lines of ours on stderr: overcommit, for one, takes them
/// for errors of the `rubocop` that it has called.
pub(super) fn are_unwanted(env: &Env, err_is_terminal: bool) -> bool {
    !err_is_terminal && TakenOver::read(env).is_some()
}

/// What RuboCop said, and what it did if `tells`. `said` are the lines we have
/// printed.
pub(super) fn fallback(
    summary: &Summary,
    env: &Env,
    said: &[String],
    tells: bool,
    explain: bool,
    err: &mut dyn Write,
) -> io::Result<()> {
    for line in summary.output.lines() {
        if !said
            .iter()
            .any(|text| text.lines().any(|known| known == line))
        {
            writeln!(err, "{line}")?;
        }
    }
    if !tells {
        return Ok(());
    }
    let linted = summary.inspected - summary.correcting;
    let files = count(linted, "file");
    if summary.correcting > 0 {
        let files = count(summary.correcting, "file");
        writeln!(err, "rustycop: RuboCop corrected {files}.")?;
    }
    if linted > 0 && summary.cops.is_empty() && !summary.whole.is_empty() {
        writeln!(err, "rustycop: RuboCop inspected {files}.")?;
    } else if linted > 0 && summary.cops.is_empty() {
        writeln!(err, "rustycop: RuboCop read the directives in {files}.")?;
    } else if linted > 0 {
        let asked = summary.asked.as_ref().map(BTreeMap::len);
        let cops = count(asked.unwrap_or(summary.cops.len()), "cop");
        writeln!(err, "rustycop: RuboCop ran {cops} on {files}.")?;
    } else if summary.correcting == 0 && summary.has_started {
        writeln!(
            err,
            "rustycop: RuboCop loaded the project's Ruby code, for the cops and files it may add."
        )?;
    }
    if let Some((path, panic)) = summary.panicked.first_key_value() {
        let (path, files) = (env.smart(path), count(summary.panicked.len(), "file"));
        writeln!(
            err,
            "rustycop: {files} went to RuboCop because of a bug in RustyCop. In {path}: {panic}\n\
             Please report it to {WHERE_TO_REPORT}."
        )?;
    }
    if let Some(why) = summary.disagreement() {
        writeln!(
            err,
            "rustycop: RuboCop ran every cop on all files because of a bug in RustyCop: {why}\n\
             Please report it to {WHERE_TO_REPORT}."
        )?;
    }
    if explain {
        writeln!(
            err,
            "RuboCop inspected {linted} of {} files",
            summary.targets
        )?;
        if let Some(workers) = &summary.workers {
            writeln!(err, "  {workers}")?;
        }
        let mut reasons: BTreeMap<&str, usize> = BTreeMap::new();
        for reason in summary.cops.values() {
            *reasons.entry(reason).or_default() += 1;
        }
        for (reason, cops) in reasons {
            writeln!(err, "  {} are RuboCop's: {reason}", count(cops, "cop"))?;
        }
        let asked = summary.asked.iter().flatten();
        let mut asked: Vec<_> = asked
            .flat_map(|(cop, reasons)| reasons.iter().map(move |why| (cop, why)))
            .collect();
        asked.sort_by_key(|(_, (_, files))| std::cmp::Reverse(**files));
        for (cop, (reason, files)) in asked.iter().take(10) {
            let colon = if reason.is_empty() { "" } else { ": " };
            let files = count(**files, "file");
            writeln!(err, "  {cop} needed it for {files}{colon}{reason}")?;
        }
        if let Some(more @ 1..) = asked.len().checked_sub(10) {
            writeln!(err, "  and {}", count(more, "more reason"))?;
        }
        for (reason, files) in &summary.whole {
            writeln!(
                err,
                "  {} are RuboCop's alone: {reason}",
                count(*files, "file")
            )?;
        }
    }
    Ok(())
}

/// Cops that failed.
pub(super) fn errors(errors: &[String], style: Style, err: &mut dyn Write) -> io::Result<()> {
    if errors.is_empty() {
        return Ok(());
    }
    let heading = format!("\n{} occurred:", count(errors.len(), "error"));
    writeln!(err, "{}", style.red(&heading))?;
    for error in errors {
        writeln!(err, "{}", style.red(error))?;
    }
    let report = format!(
        "These are bugs in the cops, not in your code. To get results without a cop, pass --except \
         and its name. If it is RustyCop's own, please report it to {WHERE_TO_REPORT}."
    );
    writeln!(err, "{}", style.yellow(&report))
}

/// One line about the cop with the most offenses.
pub(super) fn how_to_learn_more(
    offenses: &BTreeMap<String, usize>,
    err: &mut dyn Write,
) -> io::Result<()> {
    // Syntax errors need no explanation, and can't be switched off.
    let cops = offenses.iter().filter(|(cop, _)| *cop != "Lint/Syntax");
    match cops.rev().max_by_key(|(_, count)| **count) {
        Some((cop, _)) => writeln!(
            err,
            "\nFor why, and how to allow it or switch it off: rustycop --explain {cop}"
        ),
        None => Ok(()),
    }
}

/// What a file needs RuboCop for, if a cop or the parser left it to RuboCop.
pub(super) fn left_to_rubocop(
    report: &FileReport,
    correcting: Option<Correcting>,
    path: &str,
) -> Option<String> {
    if report.unsupported.is_some() {
        return Some(format!("only RuboCop can read {path}"));
    }
    if let Some(reason) = not_corrected(report, correcting) {
        return Some(format!("only RuboCop can correct {path}: {reason}"));
    }
    let left = report.handed_over.first().map(|left| &*left.cop);
    let cop = left.or(report.switched_on.first().map(String::as_str))?;
    Some(format!("{cop} needs RuboCop for {path}"))
}

/// Files that only RuboCop can correct, or finish correcting, with the reasons.
pub(super) fn uncorrected(files: &[String], err: &mut dyn Write) -> io::Result<()> {
    if files.is_empty() {
        return Ok(());
    }
    let number = count(files.len(), "file");
    writeln!(err, "\n{number} not corrected, or not entirely:")?;
    for file in files {
        writeln!(err, "  {file}")?;
    }
    writeln!(err, "Leave out --no-fallback to have RuboCop correct them.")
}

/// Files that cops left to RuboCop, by cop, with the reasons.
pub(super) fn handed_over(
    cops: &BTreeMap<Arc<str>, Vec<String>>,
    err: &mut dyn Write,
) -> io::Result<()> {
    for (cop, files) in cops {
        let were = if files.len() == 1 { "was" } else { "were" };
        let files_were = format!("{} {were}", count(files.len(), "file"));
        writeln!(
            err,
            "\n{files_were} not checked by {cop}, which needs RuboCop there:"
        )?;
        for file in files {
            writeln!(err, "  {file}")?;
        }
    }
    if cops.is_empty() {
        return Ok(());
    }
    writeln!(err, "Leave out --no-fallback to have RuboCop inspect them.")
}

const WHERE_TO_REPORT: &str = concat!(
    env!("CARGO_PKG_REPOSITORY"),
    "/issues with the version, ",
    env!("CARGO_PKG_VERSION")
);

/// Files that no cop has seen. The run fails, as it can't vouch for them.
pub(super) fn unsupported(files: &[String], style: Style, err: &mut dyn Write) -> io::Result<()> {
    if files.is_empty() {
        return Ok(());
    }
    let heading = format!(
        "\n{} could not be inspected without RuboCop:",
        count(files.len(), "file")
    );
    writeln!(err, "{}", style.red(&heading))?;
    for file in files {
        writeln!(err, "  {file}")?;
    }
    if files.iter().any(|file| file.contains(PANICKED)) {
        writeln!(
            err,
            "A panic is a bug in RustyCop. Please report it to {WHERE_TO_REPORT}."
        )?;
    }
    writeln!(err, "Leave out --no-fallback to have RuboCop inspect them.")
}

/// RuboCop's tip about extensions for the gems in the bundle.
pub(super) fn suggest_extensions(
    options: &Options,
    config: &Config,
    env: &Env,
    io: &mut Io<'_>,
) -> io::Result<()> {
    let default = config.all_cops("DefaultFormatter").map(ToString::to_string);
    let format = options.last_format().or(default.as_deref());
    let is_unwanted = env.var("CI").is_some()
        || options.selection.only.is_some()
        || options.stdin.is_some()
        || options.formatters.iter().any(|(_, path)| path.is_some())
        || options.output_path.is_some()
        || !["p", "progress"].contains(&format.unwrap_or("p"));
    if is_unwanted {
        return Ok(());
    }
    let Some(lock) = locked_gems(env) else {
        return Ok(());
    };
    let wanted = config.suggested_extensions(&lock.dependencies);
    let (installed, mut missing): (Vec<String>, Vec<String>) = wanted
        .into_iter()
        .partition(|name| lock.dependencies.contains(name) || lock.transitive.contains(name));
    let loaded = config.extensions();
    let mut unused = installed;
    unused.retain(|name| !loaded.iter().any(|extension| extension.name == *name));
    if missing.is_empty() && unused.is_empty() {
        return Ok(());
    }
    missing.sort_unstable();
    unused.sort_unstable();
    let out = match options.stderr {
        true => &mut *io.err,
        false => &mut *io.out,
    };
    if !missing.is_empty() {
        writeln!(
            out,
            "\nTip: Based on detected gems, the following RuboCop extension libraries might be \
             helpful:"
        )?;
        for name in missing {
            writeln!(out, "  * {name} (https://rubygems.org/gems/{name})")?;
        }
    }
    if !unused.is_empty() {
        writeln!(
            out,
            "\nThe following RuboCop extension libraries are installed but not loaded in config:"
        )?;
        for name in unused {
            writeln!(out, "  * {name}")?;
        }
    }
    writeln!(
        out,
        "\nYou can opt out of this message by adding the following to your config (see \
         https://docs.rubocop.org/rubocop/plugins.html#plugin-suggestions for more options):\n  \
         AllCops:\n    SuggestExtensions: false"
    )?;
    match options.display_time {
        true => writeln!(out),
        false => Ok(()),
    }
}
