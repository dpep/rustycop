// Written by script/cops.py.

mod application_controller;
mod deprecated_active_model_errors_methods;
mod dynamic_find_by;
mod index_by;
mod unknown_env;

use crate::plugin::CopDef;

pub(super) fn add_to(cops: &mut Vec<CopDef>) {
    cops.push(application_controller::def());
    cops.push(deprecated_active_model_errors_methods::def());
    cops.push(dynamic_find_by::def());
    cops.push(index_by::def());
    cops.push(unknown_env::def());
}
