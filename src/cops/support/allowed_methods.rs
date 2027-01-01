//! The `AllowedMethods` option: RuboCop's `AllowedMethods`.

use crate::plugin::{CopConfig, Value};
use std::collections::HashSet;

#[derive(Debug, Default)]
pub struct AllowedMethods(HashSet<String>);

impl AllowedMethods {
    pub fn new(config: &CopConfig) -> Self {
        let mut methods = values(config, &["AllowedMethods"]);
        let deprecated = values(config, &["IgnoredMethods", "ExcludedMethods"]);
        if !deprecated
            .iter()
            .any(|value| matches!(value, Value::Regexp(_)))
        {
            methods.extend(deprecated);
        }
        let names = methods.into_iter().filter_map(|value| match value {
            Value::Str(name) | Value::Symbol(name) => Some(name.clone()),
            _ => None,
        });
        Self(names.collect())
    }

    /// `allowed_method?`
    pub fn allow(&self, name: &str) -> bool {
        self.0.contains(name)
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(String::as_str)
    }
}

/// Ruby's `Array(...)` of each option, in a row.
pub(super) fn values<'a>(config: &'a CopConfig, options: &[&str]) -> Vec<&'a Value> {
    let set = options.iter().filter_map(|option| config.get(option));
    set.flat_map(|value| match value {
        Value::List(list) => list.iter().collect(),
        Value::Null => Vec::new(),
        one => vec![one],
    })
    .collect()
}
