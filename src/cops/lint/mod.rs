// Written by script/cops.py.

mod duplicate_methods;
mod safe_navigation_chain;
mod shadowed_argument;
mod shadowing_outer_local_variable;
mod underscore_prefixed_variable_name;
mod unused_block_argument;
mod unused_method_argument;
mod useless_assignment;
mod void;

use crate::plugin::CopDef;

pub(super) fn add_to(cops: &mut Vec<CopDef>) {
    cops.push(duplicate_methods::def());
    cops.push(safe_navigation_chain::def());
    cops.push(shadowed_argument::def());
    cops.push(shadowing_outer_local_variable::def());
    cops.push(underscore_prefixed_variable_name::def());
    cops.push(unused_block_argument::def());
    cops.push(unused_method_argument::def());
    cops.push(useless_assignment::def());
    cops.push(void::def());
}
