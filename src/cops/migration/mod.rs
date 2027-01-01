// Written by script/cops.py.

mod department_name;

use crate::plugin::CopDef;

pub(super) fn add_to(cops: &mut Vec<CopDef>) {
    cops.push(department_name::def());
}
