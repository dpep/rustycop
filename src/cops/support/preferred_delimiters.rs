//! The `PreferredDelimiters` of `Style/PercentLiteralDelimiters`.

use crate::plugin::{ConfigError, CopConfig, Map, Value};

const TYPES: [&str; 10] = ["%", "%i", "%I", "%q", "%Q", "%r", "%s", "%w", "%W", "%x"];

#[derive(Default)]
pub struct PreferredDelimiters(Vec<(&'static str, [char; 2])>);

impl PreferredDelimiters {
    /// # Errors
    /// On a key that isn't such a type, or `default`.
    pub fn new(config: &CopConfig) -> Result<Self, ConfigError> {
        let config = config.for_cop("Style/PercentLiteralDelimiters");
        let Some(options) = config.get("PreferredDelimiters").and_then(Value::as_map) else {
            return Ok(Self::default());
        };
        let invalid = options.iter().map(|(key, _)| key);
        let invalid: Vec<&str> = invalid
            .filter(|key| *key != "default" && !TYPES.contains(key))
            .collect();
        if !invalid.is_empty() {
            return Err(ConfigError(format!(
                "Invalid preferred delimiter config key: {}",
                invalid.join(", ")
            )));
        }
        let pairs = TYPES.iter().filter_map(|&name| {
            let pair = delimiters(options, name).or_else(|| delimiters(options, "default"));
            Some((name, pair?))
        });
        Ok(Self(pairs.collect()))
    }

    /// For a literal that starts with `%w`, `%` and so on.
    pub fn get(&self, percent: &str) -> Option<[char; 2]> {
        let mut pairs = self.0.iter();
        pairs
            .find(|(name, _)| *name == percent)
            .map(|(_, pair)| *pair)
    }
}

fn delimiters(options: &Map, key: &str) -> Option<[char; 2]> {
    let mut chars = options.get(key)?.as_str()?.chars();
    Some([chars.next()?, chars.next()?])
}
