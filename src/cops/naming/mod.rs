// Written by script/cops.py.

mod accessor_method_name;
mod ascii_identifiers;
mod binary_operator_parameter_name;
mod block_forwarding;
mod block_parameter_name;
mod class_and_module_camel_case;
mod constant_name;
mod file_name;
mod heredoc_delimiter_case;
mod heredoc_delimiter_naming;
mod memoized_instance_variable_name;
mod method_name;
mod method_parameter_name;
mod predicate_method;
mod predicate_prefix;
mod rescued_exceptions_variable_name;
mod variable_name;
mod variable_number;

use crate::plugin::CopDef;

pub(super) fn add_to(cops: &mut Vec<CopDef>) {
    cops.push(accessor_method_name::def());
    cops.push(ascii_identifiers::def());
    cops.push(binary_operator_parameter_name::def());
    cops.push(block_forwarding::def());
    cops.push(block_parameter_name::def());
    cops.push(class_and_module_camel_case::def());
    cops.push(constant_name::def());
    cops.push(file_name::def());
    cops.push(heredoc_delimiter_case::def());
    cops.push(heredoc_delimiter_naming::def());
    cops.push(memoized_instance_variable_name::def());
    cops.push(method_name::def());
    cops.push(method_parameter_name::def());
    cops.push(predicate_method::def());
    cops.push(predicate_prefix::def());
    cops.push(rescued_exceptions_variable_name::def());
    cops.push(variable_name::def());
    cops.push(variable_number::def());
}
