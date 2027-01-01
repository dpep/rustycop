// Written by script/cops.py.

mod ascii_identifiers;
mod block_parameter_name;
mod file_name;
mod method_name;
mod method_parameter_name;
mod predicate_method;
mod predicate_prefix;
mod rescued_exceptions_variable_name;
mod variable_name;
mod variable_number;

use crate::plugin::CopDef;

pub(super) fn add_to(cops: &mut Vec<CopDef>) {
    cops.push(ascii_identifiers::def());
    cops.push(block_parameter_name::def());
    cops.push(file_name::def());
    cops.push(method_name::def());
    cops.push(method_parameter_name::def());
    cops.push(predicate_method::def());
    cops.push(predicate_prefix::def());
    cops.push(rescued_exceptions_variable_name::def());
    cops.push(variable_name::def());
    cops.push(variable_number::def());
}
