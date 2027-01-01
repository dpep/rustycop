// Written by script/cops.py.

mod guard_clause;
mod hash_syntax;
mod nested_ternary_operator;
mod redundant_parentheses;
mod redundant_self;
mod string_literals;
mod trailing_comma_in_arguments;
mod while_until_modifier;

use crate::plugin::CopDef;

pub(super) fn add_to(cops: &mut Vec<CopDef>) {
    cops.push(guard_clause::def());
    cops.push(hash_syntax::def());
    cops.push(nested_ternary_operator::def());
    cops.push(redundant_parentheses::def());
    cops.push(redundant_self::def());
    cops.push(string_literals::def());
    cops.push(trailing_comma_in_arguments::def());
    cops.push(while_until_modifier::def());
}
