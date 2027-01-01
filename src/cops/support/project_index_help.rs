//! Cops that consult RuboCop's index of a whole project. With `AllCops/UseProjectIndex`
//! a project is RuboCop's, so here there is never an index.

use crate::plugin::{Cop, CopDef, Interests};

/// A cop that finds nothing without the index.
pub fn only_with_index(name: &'static str) -> CopDef {
    CopDef::new(name, |_| Ok(OnlyWithIndex))
}

struct OnlyWithIndex;

impl Cop for OnlyWithIndex {
    fn interests(&self) -> Interests {
        Interests::new()
    }
}
