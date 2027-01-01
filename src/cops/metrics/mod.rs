// Written by script/cops.py.

mod abc_size;
mod block_length;
mod block_nesting;
mod class_length;
mod collection_literal_length;
mod cyclomatic_complexity;
mod method_length;
mod module_length;
mod parameter_lists;
mod perceived_complexity;

use crate::plugin::CopDef;

pub(super) fn add_to(cops: &mut Vec<CopDef>) {
    cops.push(abc_size::def());
    cops.push(block_length::def());
    cops.push(block_nesting::def());
    cops.push(class_length::def());
    cops.push(collection_literal_length::def());
    cops.push(cyclomatic_complexity::def());
    cops.push(method_length::def());
    cops.push(module_length::def());
    cops.push(parameter_lists::def());
    cops.push(perceived_complexity::def());
}
