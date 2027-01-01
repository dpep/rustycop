// Written by script/cops.py.

mod unused_block_argument;
mod useless_assignment;

use crate::plugin::CopDef;

pub(super) fn add_to(cops: &mut Vec<CopDef>) {
    cops.push(unused_block_argument::def());
    cops.push(useless_assignment::def());
}
