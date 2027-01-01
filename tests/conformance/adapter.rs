//! Connects the harness to the engine. This is the only file that changes when
//! the engine's API does.

use crate::fixture::{Case, Correction, Edit, Offense};
use crate::runner::Outcome;
use rustycop::plugin::{CopConfig, CopDef, Value};
use rustycop::testing::{self, Allowed, LintError, Reported};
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
        Ok(report) => match report.errors.first() {
            Some(error) => Outcome::Error(format!("{} ({})", error.message, error.thrown_at)),
            None => {
                let shown = report.offenses.into_iter().filter(|o| !o.suppressed);
                let allowed = report.allowed.into_iter().next();
                Outcome::Found(
                    shown.map(offense).collect(),
                    allowed.map(|(_, allowed)| allowed).unwrap_or_default(),
                )
            }
        },
        // RuboCop runs no cop on such a file either.
        Err(LintError::Source(Some(_))) => Outcome::Found(Vec::new(), Allowed::default()),
        Err(error) => Outcome::Error(error.to_string()),
    }
}

fn offense(found: Reported) -> Offense {
    Offense {
        start_line: found.at.start_line,
        start_column: found.at.start_column,
        last_line: found.at.last_line,
        last_column: found.at.last_column,
        length: found.at.length(),
        severity: found.severity.name().into(),
        message: found.message.into_owned(),
        correctable: found.correctable,
        correction: found.correction.map(|correction| Correction {
            safe: correction.safe,
            edits: correction
                .edits
                .into_iter()
                .map(|edit| Edit {
                    begin_pos: edit.at.begin_pos,
                    end_pos: edit.at.end_pos,
                    replacement: edit.replacement,
                })
                .collect(),
        }),
    }
}
