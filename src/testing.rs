//! Run one cop on one piece of source, in-process. For tests of cops.

use crate::cli::lint::{File, Inspected, Native};
use crate::config::{Config, ConfigError, CopConfig, CopSet, Selection, join, similar};
use crate::cop::{CopDef, Plugin};
use crate::engine::{Failure, Plans, STACK, Worker};
use crate::source::NO_FILE;
use std::sync::Arc;

pub use crate::cop::{Allowed, Settings, Severity};
pub use crate::engine::{CopError, Correction, Edit, HandedOver, Location, Report, Reported};

/// Why a cop could not be run.
#[derive(Debug)]
#[non_exhaustive]
pub enum LintError {
    Config(ConfigError),
    /// The source doesn't parse: `Lint/Syntax`'s offenses, if we can tell.
    Source(Option<Box<Report>>),
    /// The cop panicked.
    Cop(CopError),
}

impl std::fmt::Display for LintError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LintError::Config(err) => err.fmt(f),
            LintError::Source(Some(report)) => match report.offenses.first() {
                Some(offense) => f.write_str(&offense.message),
                None => f.write_str("invalid source"),
            },
            LintError::Cop(error) => {
                write!(f, "{}: {} ({})", error.cop, error.message, error.thrown_at)
            }
            LintError::Source(None) => f.write_str("source that only RuboCop can read"),
        }
    }
}

impl std::error::Error for LintError {}

/// The cops this crate comes with.
pub fn built_in_cops() -> Vec<CopDef> {
    crate::cops::all()
}

/// Lints `source` with one of a plugin's cops, in a project with this `.rubocop.yml`.
/// The cop runs even if that is empty, or switches it off.
///
/// ```
/// # use rustycop::plugin::{Cop, CopDef, Cx, Interests, Node, Plugin};
/// # struct NoSleep(i64);
/// # impl Cop for NoSleep {
/// #     fn interests(&self) -> Interests { Interests::new().sends(&["sleep"]) }
/// #     fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) { cx.offense(node, "No.") }
/// # }
/// # let defaults = "Acme/NoSleep: {Enabled: true, Max: 1}";
/// # let plugin = Plugin::new("rubocop-acme", "1.0", defaults)
/// #     .cop(CopDef::new("Acme/NoSleep", |config| Ok(NoSleep(config.limit("Max")?))));
/// use rustycop::testing::check;
///
/// let report = check(&plugin, "Acme/NoSleep", "Acme/NoSleep: {Max: 5}", "sleep 9\n").unwrap();
/// assert_eq!(report.offenses[0].at.start_line, 1);
/// ```
///
/// # Errors
/// When the plugin has no such cop, a config has a mistake or an option that the cop
/// doesn't have, the source is invalid, or the cop panics.
pub fn check(
    plugin: &Plugin,
    cop: &str,
    config: &str,
    source: impl Into<Vec<u8>>,
) -> Result<Report, LintError> {
    let rejected = |message| LintError::Config(ConfigError(message));
    let Some(def) = plugin.cops.iter().find(|def| def.name == cop) else {
        let names = plugin.cops.iter().map(|def| &*def.name);
        let hint = match similar(cop, names).first() {
            Some(name) => format!("; did you mean {name}?"),
            None => String::new(),
        };
        return Err(rejected(format!("{} has no cop {cop}{hint}", plugin.name)));
    };
    let config = Config::of_plugin(plugin.config(), config);
    let config = config.map_err(|error| rejected(error.to_string()))?;
    let mut report = lint(def, &config.cop(cop), None, source)?;
    match report.errors.is_empty() {
        true => Ok(report),
        false => Err(LintError::Cop(report.errors.remove(0))),
    }
}

/// Lints `source` with one cop, as the command line does with `--only`. For directives,
/// there are also the cops that the config has a section for.
///
/// The config is used as it is, and decides the target Ruby. A cop that
/// doesn't support that Ruby, or whose Include and Exclude leave `path` out,
/// reports nothing. What a `# rubocop:` comment covers is there, marked as
/// suppressed.
///
/// `path` is relative to the project. Without one, Include and Exclude don't
/// apply.
///
/// # Errors
/// When the cop rejects its config, or the source is invalid.
pub fn lint(
    cop: &CopDef,
    config: &CopConfig,
    path: Option<&str>,
    source: impl Into<Vec<u8>>,
) -> Result<Report, LintError> {
    let rejected = |message| LintError::Config(ConfigError(message));
    let config = config.whole();
    let selection = Selection {
        only: Some(vec![cop.name.to_string()]),
        ..Selection::default()
    };
    let mut cops = CopSet::new(config.clone(), &selection).map_err(|e| rejected(e.to_string()))?;
    cops.bring_back(config.settings().keys());
    let path = match path {
        None => NO_FILE.into(),
        Some(path) if path.starts_with('/') => path.into(),
        Some(path) => join(config.base_dir(), path),
    };
    let file = File {
        path: &path,
        cops: &Arc::new(cops),
        bytes: source.into(),
        ignore_directives: false,
        correcting: None,
    };
    let native = Native::new([cop.clone()]);
    let result = std::thread::scope(|scope| {
        // Deep nesting overflows the stack that a test has.
        let thread = std::thread::Builder::new().stack_size(STACK);
        let inspect = || native.inspect(&mut Worker::default(), &Plans::new(), file);
        let thread = thread.spawn_scoped(scope, inspect);
        let result = thread.expect("start a thread").join();
        result.unwrap_or_else(|panic| std::panic::resume_unwind(panic))
    });
    let Inspected {
        report, failure, ..
    } = result.map_err(rejected)?;
    match failure {
        None => Ok(report),
        Some(Failure::Unsupported(_)) => Err(LintError::Source(None)),
        Some(_) => Err(LintError::Source(Some(Box::new(report)))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An overflow would end the whole test program.
    #[test]
    fn nesting_is_no_danger_to_a_tests_thread() {
        let cop = built_in_cops().swap_remove(0);
        let config = CopConfig::from_sections(&cop.name, crate::config::Map::new());
        for (open, close) in [("a && (", ")"), ("-> { ", " }"), ("[", "]")] {
            let code = [&open.repeat(20_000), "1", &close.repeat(20_000)].concat();
            assert!(lint(&cop, &config, None, code).is_err(), "{open}");
        }
    }
}
