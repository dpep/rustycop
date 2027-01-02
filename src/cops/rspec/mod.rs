// Written by script/cops.py.

mod focus;

use crate::plugin::CopDef;

pub(super) fn add_to(cops: &mut Vec<CopDef>) {
    cops.push(focus::def());
}
