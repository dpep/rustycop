// Written by script/cops.py.

mod compound_hash;
mod eval;
mod io_methods;
mod json_load;
mod marshal_load;
mod open;
mod yaml_load;

use crate::plugin::CopDef;

pub(super) fn add_to(cops: &mut Vec<CopDef>) {
    cops.push(compound_hash::def());
    cops.push(eval::def());
    cops.push(io_methods::def());
    cops.push(json_load::def());
    cops.push(marshal_load::def());
    cops.push(open::def());
    cops.push(yaml_load::def());
}
