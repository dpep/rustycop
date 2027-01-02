// Written by script/cops.py.

mod described_class;
mod empty_example_group;
mod empty_line_after_example;
mod empty_line_after_example_group;
mod empty_line_after_final_let;
mod empty_line_after_hook;
mod empty_line_after_subject;
mod example_wording;
mod excessive_docstring_spacing;
mod focus;
mod instance_spy;
mod let_setup;
mod message_spies;
mod multiple_expectations;
mod multiple_memoized_helpers;
mod multiple_subjects;
mod named_subject;
mod overwriting_setup;
mod pending_without_reason;
mod repeated_description;
mod repeated_example;
mod repeated_example_group_body;
mod repeated_example_group_description;
mod repeated_subject_call;
mod scattered_setup;
mod shared_examples;
mod subject_stub;
mod void_expect;

use crate::plugin::CopDef;

pub(super) fn add_to(cops: &mut Vec<CopDef>) {
    cops.push(described_class::def());
    cops.push(empty_example_group::def());
    cops.push(empty_line_after_example::def());
    cops.push(empty_line_after_example_group::def());
    cops.push(empty_line_after_final_let::def());
    cops.push(empty_line_after_hook::def());
    cops.push(empty_line_after_subject::def());
    cops.push(example_wording::def());
    cops.push(excessive_docstring_spacing::def());
    cops.push(focus::def());
    cops.push(instance_spy::def());
    cops.push(let_setup::def());
    cops.push(message_spies::def());
    cops.push(multiple_expectations::def());
    cops.push(multiple_memoized_helpers::def());
    cops.push(multiple_subjects::def());
    cops.push(named_subject::def());
    cops.push(overwriting_setup::def());
    cops.push(pending_without_reason::def());
    cops.push(repeated_description::def());
    cops.push(repeated_example::def());
    cops.push(repeated_example_group_body::def());
    cops.push(repeated_example_group_description::def());
    cops.push(repeated_subject_call::def());
    cops.push(scattered_setup::def());
    cops.push(shared_examples::def());
    cops.push(subject_stub::def());
    cops.push(void_expect::def());
}
