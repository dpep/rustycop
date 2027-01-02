// Written by script/cops.py.

mod duplicated_gem;
mod duplicated_group;
mod gem_filename;
mod insecure_protocol_source;
mod ordered_gems;

use crate::plugin::CopDef;

pub(super) fn add_to(cops: &mut Vec<CopDef>) {
    cops.push(duplicated_gem::def());
    cops.push(duplicated_group::def());
    cops.push(gem_filename::def());
    cops.push(insecure_protocol_source::def());
    cops.push(ordered_gems::def());
}
