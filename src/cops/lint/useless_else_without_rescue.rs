//! Adapted from RuboCop's `lint/useless_else_without_rescue.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Interests};

/// Finds nothing: where such an `else` is valid, in Ruby 2.5 and below, Prism rejects it, and
/// the file is RuboCop's.
pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/UselessElseWithoutRescue", |_config| {
        Ok(UselessElseWithoutRescue)
    })
    .max_ruby(2, 5)
}

struct UselessElseWithoutRescue;

impl Cop for UselessElseWithoutRescue {
    fn interests(&self) -> Interests {
        Interests::new()
    }
}
