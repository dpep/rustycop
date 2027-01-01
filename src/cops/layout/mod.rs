// Written by script/cops.py.

mod array_alignment;
mod indentation_consistency;
mod indentation_width;
mod line_length;
mod redundant_line_break;
mod space_around_operators;
mod space_inside_parens;

use crate::plugin::CopDef;

pub(super) fn add_to(cops: &mut Vec<CopDef>) {
    cops.push(array_alignment::def());
    cops.push(indentation_consistency::def());
    cops.push(indentation_width::def());
    cops.push(line_length::def());
    cops.push(redundant_line_break::def());
    cops.push(space_around_operators::def());
    cops.push(space_inside_parens::def());
}
