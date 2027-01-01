// Written by script/cops.py.

mod trailing_comma_in_arguments;

use crate::plugin::CopDef;

pub(super) fn add_to(cops: &mut Vec<CopDef>) {
    cops.push(trailing_comma_in_arguments::def());
}
