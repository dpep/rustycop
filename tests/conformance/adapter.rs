//! Connects the harness to the engine. This is the only file that changes when
//! the engine's API does.

use crate::fixture::Case;
use crate::offense;
use crate::runner::Outcome;
use rustycop::plugin::{CopConfig, CopDef, Value};
use rustycop::testing::{self, Allowed, LintError};
use std::collections::HashMap;
use std::sync::LazyLock;

/// Run `case.cop` alone over `case.source`. See `Linter` and `Case` for what
/// is expected of it.
pub(crate) fn lint(case: &Case) -> Outcome {
    static COPS: LazyLock<HashMap<String, CopDef>> = LazyLock::new(|| {
        let cops = testing::built_in_cops().into_iter();
        cops.map(|cop| (cop.name.to_string(), cop)).collect()
    });
    let Some(cop) = COPS.get(&case.cop) else {
        return Outcome::NotPorted;
    };
    let config = case.config.iter().map(|(k, v): (_, &Value)| (k, v.clone()));
    let config = CopConfig::from_sections(&case.cop, config.collect());
    match testing::lint(cop, &config, case.file.as_deref(), case.source.clone()) {
        Ok(report) => offense::outcome(report, case.records_suppressed()),
        // RuboCop runs no cop on such a file either.
        Err(LintError::Source(Some(_))) => Outcome::Found(Vec::new(), Allowed::default()),
        Err(error) => Outcome::Error(error.to_string()),
    }
}
