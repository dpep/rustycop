// Written by script/cops.py.

mod array_alignment;
mod empty_comment;
mod empty_line_between_defs;
mod empty_lines;
mod empty_lines_around_arguments;
mod empty_lines_around_begin_body;
mod empty_lines_around_block_body;
mod empty_lines_around_class_body;
mod empty_lines_around_exception_handling_keywords;
mod empty_lines_around_method_body;
mod empty_lines_around_module_body;
mod end_of_line;
mod indentation_consistency;
mod indentation_style;
mod indentation_width;
mod initial_indentation;
mod leading_empty_lines;
mod line_length;
mod redundant_line_break;
mod space_around_operators;
mod space_inside_parens;
mod trailing_empty_lines;

use crate::plugin::CopDef;

pub(super) fn add_to(cops: &mut Vec<CopDef>) {
    cops.push(array_alignment::def());
    cops.push(empty_comment::def());
    cops.push(empty_line_between_defs::def());
    cops.push(empty_lines::def());
    cops.push(empty_lines_around_arguments::def());
    cops.push(empty_lines_around_begin_body::def());
    cops.push(empty_lines_around_block_body::def());
    cops.push(empty_lines_around_class_body::def());
    cops.push(empty_lines_around_exception_handling_keywords::def());
    cops.push(empty_lines_around_method_body::def());
    cops.push(empty_lines_around_module_body::def());
    cops.push(end_of_line::def());
    cops.push(indentation_consistency::def());
    cops.push(indentation_style::def());
    cops.push(indentation_width::def());
    cops.push(initial_indentation::def());
    cops.push(leading_empty_lines::def());
    cops.push(line_length::def());
    cops.push(redundant_line_break::def());
    cops.push(space_around_operators::def());
    cops.push(space_inside_parens::def());
    cops.push(trailing_empty_lines::def());
}
