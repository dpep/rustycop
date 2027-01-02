//! RuboCop's `MinBranchesCount`.

use crate::plugin::{ConfigError, CopConfig};

/// `min_branches_count`
///
/// # Errors
/// If it is no positive integer.
pub fn min_branches_count(config: &CopConfig) -> Result<usize, ConfigError> {
    let count = match config.get("MinBranchesCount") {
        Some(count) if count.is_truthy() => count.as_int(),
        _ => Some(3),
    };
    let count = count.filter(|count| *count > 0);
    let error = || ConfigError("MinBranchesCount needs to be a positive integer!".into());
    count.map(|count| count as usize).ok_or_else(error)
}
