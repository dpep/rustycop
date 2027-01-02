// Written by script/cops.py.

mod empty_example_group;
mod empty_line_after_example_group;
mod empty_line_after_final_let;
mod focus;
mod multiple_subjects;
mod named_subject;
mod repeated_description;
mod subject_stub;

use crate::plugin::CopDef;

pub(super) fn add_to(cops: &mut Vec<CopDef>) {
    cops.push(empty_example_group::def());
    cops.push(empty_line_after_example_group::def());
    cops.push(empty_line_after_final_let::def());
    cops.push(focus::def());
    cops.push(multiple_subjects::def());
    cops.push(named_subject::def());
    cops.push(repeated_description::def());
    cops.push(subject_stub::def());
}
