// Written by script/cops.py.

mod duplicate_methods;
mod safe_navigation_chain;
mod unused_block_argument;
mod useless_assignment;
mod void;

use crate::plugin::CopDef;

pub(super) fn add_to(cops: &mut Vec<CopDef>) {
    cops.push(duplicate_methods::def());
    cops.push(safe_navigation_chain::def());
    cops.push(unused_block_argument::def());
    cops.push(useless_assignment::def());
    cops.push(void::def());
}
