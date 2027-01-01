//! Run one cop on one piece of source, in-process. For tests of cops.

use crate::cli::lint::{File, Inspected, Native};
use crate::config::{Config, ConfigError, CopConfig, CopSet, Selection, join};
use crate::cop::{CopDef, Plugin};
use crate::engine::{Failure, Plans, Worker};
use crate::source::NO_FILE;
use std::cell::RefCell;
use std::sync::Arc;

pub use crate::cop::{Allowed, Settings, Severity};
pub use crate::engine::{CopError, Correction, Edit, HandedOver, Location, Report, Reported};

/// Why a cop could not be run.
#[derive(Debug)]
#[non_exhaustive]
pub enum LintError {
    Config(ConfigError),
    /// The source doesn't parse: `Lint/Syntax`'s offenses, if we can tell.
    Source(Option<Report>),
}

impl std::fmt::Display for LintError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LintError::Config(err) => err.fmt(f),
            LintError::Source(Some(report)) => match report.offenses.first() {
                Some(offense) => f.write_str(&offense.message),
                None => f.write_str("invalid source"),
            },
            LintError::Source(None) => f.write_str("source that only RuboCop can read"),
        }
    }
}

impl std::error::Error for LintError {}

/// The cops this crate comes with.
pub fn built_in_cops() -> Vec<CopDef> {
    crate::cops::all()
}

/// The config of a plugin's cop in a project that has none: RuboCop's defaults,
/// with the plugin's.
///
/// # Errors
/// When the plugin's `default.yml` is invalid.
pub fn default_config(plugin: &Plugin, cop: &str) -> Result<CopConfig, ConfigError> {
    let config = Config::of_plugin(plugin.config());
    Ok(config
        .map_err(|error| ConfigError(error.to_string()))?
        .cop(cop))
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
    thread_local! {
        static WORKER: RefCell<Worker> = RefCell::default();
    }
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
    };
    // Taken, so that a cop under test may lint something itself.
    let mut worker = WORKER.take();
    let result = Native::new([cop.clone()]).inspect(&mut worker, &Plans::new(), file);
    WORKER.set(worker);
    let Inspected {
        report, failure, ..
    } = result.map_err(rejected)?;
    match failure {
        None => Ok(report),
        Some(Failure::Unsupported(_)) => Err(LintError::Source(None)),
        Some(_) => Err(LintError::Source(Some(report))),
    }
}
