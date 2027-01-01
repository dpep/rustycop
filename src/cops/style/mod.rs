// Written by script/cops.py.

mod file_null;
mod frozen_string_literal_comment;
mod guard_clause;
mod hash_each_methods;
mod hash_syntax;
mod hash_transform_keys;
mod hash_transform_values;
mod infinite_loop;
mod nested_ternary_operator;
mod redundant_argument;
mod redundant_parentheses;
mod redundant_self;
mod semicolon;
mod string_literals;
mod trailing_comma_in_arguments;
mod while_until_modifier;

use crate::plugin::CopDef;

pub(super) fn add_to(cops: &mut Vec<CopDef>) {
    cops.push(file_null::def());
    cops.push(frozen_string_literal_comment::def());
    cops.push(guard_clause::def());
    cops.push(hash_each_methods::def());
    cops.push(hash_syntax::def());
    cops.push(hash_transform_keys::def());
    cops.push(hash_transform_values::def());
    cops.push(infinite_loop::def());
    cops.push(nested_ternary_operator::def());
    cops.push(redundant_argument::def());
    cops.push(redundant_parentheses::def());
    cops.push(redundant_self::def());
    cops.push(semicolon::def());
    cops.push(string_literals::def());
    cops.push(trailing_comma_in_arguments::def());
    cops.push(while_until_modifier::def());
}
