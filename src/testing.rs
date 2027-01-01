//! Run one cop on one piece of source, in-process. For tests of cops.

use crate::config::{ConfigError, CopConfig};
use crate::cop::CopDef;
use crate::engine::{ActiveCop, Plan, Worker};
use std::cell::RefCell;

pub use crate::cop::Severity;
pub use crate::engine::{CopError, Correction, Edit, Location, Report, Reported};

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

/// Lints `source` with one cop, as the command line would.
///
/// The config is used as it is, and decides the target Ruby. A cop that
/// doesn't support that Ruby reports nothing. Include and Exclude are not
/// consulted, and neither are `# rubocop:` comments.
///
/// # Errors
/// When the cop rejects its config, or the source is invalid.
pub fn lint(
    cop: &CopDef,
    config: &CopConfig,
    path: &str,
    source: impl Into<Vec<u8>>,
) -> Result<Report, LintError> {
    let ruby = config.target_ruby();
    thread_local! {
        static WORKER: RefCell<Worker> = RefCell::default();
    }
    let active = ActiveCop::new(0, cop, config).map_err(LintError::Config)?;
    if !cop.meta.supports(ruby) {
        return Ok(Report::default());
    }
    let plan = Plan::new(vec![active]);
    // Taken, so that a cop under test may lint something itself.
    let mut worker = WORKER.take();
    let result = match worker.parse(path, source.into(), ruby) {
        Ok(_) => Ok(worker.scan(&plan, &|_| true, &|_, _, _| false)),
        Err(failure) => Err(LintError::Source(worker.failed(
            &failure,
            ruby,
            &|_, _, _| false,
        ))),
    };
    WORKER.set(worker);
    result
}
