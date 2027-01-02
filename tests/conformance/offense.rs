//! An engine's report in the harness's terms.

use crate::fixture::{Correction, Edit, Offense};
use crate::runner::Outcome;
use rustycop::testing::{Report, Reported};

pub(crate) fn outcome(report: Report, with_suppressed: bool) -> Outcome {
    if let Some(error) = report.errors.first() {
        return Outcome::Error(format!("{} ({})", error.message, error.thrown_at));
    }
    let shown = report
        .offenses
        .into_iter()
        .filter(|o| with_suppressed || !o.suppressed);
    let allowed = report.allowed.into_iter().next();
    Outcome::Found(
        shown.map(offense).collect(),
        allowed.map(|(_, allowed)| allowed).unwrap_or_default(),
    )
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
        suppressed: found.suppressed,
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
