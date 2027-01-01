//! Connects the harness to the engine. This is the only file that changes when
//! the engine's API does.

use crate::fixture::Case;
use crate::runner::Outcome;

/// Run `case.cop` alone over `case.source`. See `Linter` and `Case` for what
/// is expected of it.
pub(crate) fn lint(_case: &Case) -> Outcome {
    Outcome::NotPorted
}
