//! Adapted from RuboCop's `style/hash_except.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::hash_subset::{HashSubset, Keeps};
use crate::plugin::{CopDef, Value};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/HashExcept", |config| {
        let active_support = config.all_cops("ActiveSupportExtensionsEnabled");
        Ok(HashSubset {
            keeps: Keeps::Others,
            has_active_support: active_support.is_some_and(Value::is_truthy),
        })
    })
    .min_ruby(3, 0)
}
