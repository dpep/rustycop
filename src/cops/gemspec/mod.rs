// Written by script/cops.py.

mod duplicated_assignment;
mod ordered_dependencies;
mod required_ruby_version;
mod ruby_version_globals_usage;

use crate::plugin::CopDef;

pub(super) fn add_to(cops: &mut Vec<CopDef>) {
    cops.push(duplicated_assignment::def());
    cops.push(ordered_dependencies::def());
    cops.push(required_ruby_version::def());
    cops.push(ruby_version_globals_usage::def());
}
