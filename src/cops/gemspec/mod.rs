// Written by script/cops.py.

mod add_runtime_dependency;
mod attribute_assignment;
mod deprecated_attribute_assignment;
mod development_dependencies;
mod duplicated_assignment;
mod ordered_dependencies;
mod require_mfa;
mod required_ruby_version;
mod ruby_version_globals_usage;

use crate::plugin::CopDef;

pub(super) fn add_to(cops: &mut Vec<CopDef>) {
    cops.push(add_runtime_dependency::def());
    cops.push(attribute_assignment::def());
    cops.push(deprecated_attribute_assignment::def());
    cops.push(development_dependencies::def());
    cops.push(duplicated_assignment::def());
    cops.push(ordered_dependencies::def());
    cops.push(require_mfa::def());
    cops.push(required_ruby_version::def());
    cops.push(ruby_version_globals_usage::def());
}
