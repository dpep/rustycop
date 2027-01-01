// Written by script/cops.py.

mod block_delimiters;
mod character_literal;
mod commented_keyword;
mod conditional_assignment;
mod directive_scope;
mod file_null;
mod frozen_string_literal_comment;
mod guard_clause;
mod hash_each_methods;
mod hash_syntax;
mod hash_transform_keys;
mod hash_transform_values;
mod if_unless_modifier;
mod infinite_loop;
mod line_end_concatenation;
mod nested_parenthesized_calls;
mod nested_ternary_operator;
mod percent_literal_delimiters;
mod redundant_argument;
mod redundant_parentheses;
mod redundant_self;
mod redundant_string_escape;
mod semicolon;
mod string_literals;
mod string_literals_in_interpolation;
mod trailing_comma_in_arguments;
mod while_until_modifier;

use crate::plugin::CopDef;

pub(super) fn add_to(cops: &mut Vec<CopDef>) {
    cops.push(block_delimiters::def());
    cops.push(character_literal::def());
    cops.push(commented_keyword::def());
    cops.push(conditional_assignment::def());
    cops.push(directive_scope::def());
    cops.push(file_null::def());
    cops.push(frozen_string_literal_comment::def());
    cops.push(guard_clause::def());
    cops.push(hash_each_methods::def());
    cops.push(hash_syntax::def());
    cops.push(hash_transform_keys::def());
    cops.push(hash_transform_values::def());
    cops.push(if_unless_modifier::def());
    cops.push(infinite_loop::def());
    cops.push(line_end_concatenation::def());
    cops.push(nested_parenthesized_calls::def());
    cops.push(nested_ternary_operator::def());
    cops.push(percent_literal_delimiters::def());
    cops.push(redundant_argument::def());
    cops.push(redundant_parentheses::def());
    cops.push(redundant_self::def());
    cops.push(redundant_string_escape::def());
    cops.push(semicolon::def());
    cops.push(string_literals::def());
    cops.push(string_literals_in_interpolation::def());
    cops.push(trailing_comma_in_arguments::def());
    cops.push(while_until_modifier::def());
}
