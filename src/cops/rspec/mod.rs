// Written by script/cops.py.

mod empty_example_group;
mod empty_line_after_example;
mod empty_line_after_example_group;
mod empty_line_after_final_let;
mod empty_line_after_hook;
mod empty_line_after_subject;
mod example_wording;
mod focus;
mod instance_spy;
mod let_setup;
mod multiple_subjects;
mod named_subject;
mod pending_without_reason;
mod repeated_description;
mod repeated_example;
mod repeated_example_group_body;
mod repeated_example_group_description;
mod shared_examples;
mod subject_stub;

use crate::plugin::CopDef;

pub(super) fn add_to(cops: &mut Vec<CopDef>) {
    cops.push(empty_example_group::def());
    cops.push(empty_line_after_example::def());
    cops.push(empty_line_after_example_group::def());
    cops.push(empty_line_after_final_let::def());
    cops.push(empty_line_after_hook::def());
    cops.push(empty_line_after_subject::def());
    cops.push(example_wording::def());
    cops.push(focus::def());
    cops.push(instance_spy::def());
    cops.push(let_setup::def());
    cops.push(multiple_subjects::def());
    cops.push(named_subject::def());
    cops.push(pending_without_reason::def());
    cops.push(repeated_description::def());
    cops.push(repeated_example::def());
    cops.push(repeated_example_group_body::def());
    cops.push(repeated_example_group_description::def());
    cops.push(shared_examples::def());
    cops.push(subject_stub::def());
}
