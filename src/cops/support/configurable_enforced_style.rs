//! `EnforcedStyle` and options like it. What RuboCop's mixin does for
//! `--auto-gen-config` has no counterpart.

use crate::plugin::{ConfigError, CopConfig, Value};

/// The choice made by `EnforcedStyle`, of those the cop has.
///
/// # Errors
/// On a style that isn't among them, or none.
pub fn enforced_style<S: Copy>(config: &CopConfig, styles: &[(&str, S)]) -> Result<S, ConfigError> {
    style(config, "EnforcedStyle", styles)
}

/// The same for an option with another name: RuboCop's `style_parameter_name`.
///
/// # Errors
/// On a style that isn't among them, or none.
pub fn style<S: Copy>(
    config: &CopConfig,
    option: &str,
    styles: &[(&str, S)],
) -> Result<S, ConfigError> {
    let Some(Value::Str(chosen) | Value::Symbol(chosen)) = config.get(option) else {
        return Err(ConfigError(format!("{option} is not set")));
    };
    let found = styles.iter().find(|(name, _)| name == chosen);
    found.map(|(_, style)| *style).ok_or_else(|| {
        let names: Vec<&str> = styles.iter().map(|(name, _)| *name).collect();
        let names = names.join(", ");
        ConfigError(format!("{option}: {chosen} is not one of {names}"))
    })
}
