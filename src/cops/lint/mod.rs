// Written by script/cops.py.

mod ambiguous_assignment;
mod ambiguous_block_association;
mod ambiguous_operator;
mod ambiguous_regexp_literal;
mod boolean_symbol;
mod debugger;
mod duplicate_hash_key;
mod duplicate_magic_comment;
mod duplicate_methods;
mod duplicate_require;
mod interpolation_check;
mod next_without_accumulator;
mod ordered_magic_comments;
mod parentheses_as_grouped_expression;
mod redundant_with_index;
mod require_parentheses;
mod safe_navigation_chain;
mod safe_navigation_consistency;
mod self_assignment;
mod shadowed_argument;
mod shadowing_outer_local_variable;
mod underscore_prefixed_variable_name;
mod unreachable_code;
mod unreachable_loop;
mod unused_block_argument;
mod unused_method_argument;
mod useless_access_modifier;
mod useless_assignment;
mod void;

use crate::plugin::CopDef;

pub(super) fn add_to(cops: &mut Vec<CopDef>) {
    cops.push(ambiguous_assignment::def());
    cops.push(ambiguous_block_association::def());
    cops.push(ambiguous_operator::def());
    cops.push(ambiguous_regexp_literal::def());
    cops.push(boolean_symbol::def());
    cops.push(debugger::def());
    cops.push(duplicate_hash_key::def());
    cops.push(duplicate_magic_comment::def());
    cops.push(duplicate_methods::def());
    cops.push(duplicate_require::def());
    cops.push(interpolation_check::def());
    cops.push(next_without_accumulator::def());
    cops.push(ordered_magic_comments::def());
    cops.push(parentheses_as_grouped_expression::def());
    cops.push(redundant_with_index::def());
    cops.push(require_parentheses::def());
    cops.push(safe_navigation_chain::def());
    cops.push(safe_navigation_consistency::def());
    cops.push(self_assignment::def());
    cops.push(shadowed_argument::def());
    cops.push(shadowing_outer_local_variable::def());
    cops.push(underscore_prefixed_variable_name::def());
    cops.push(unreachable_code::def());
    cops.push(unreachable_loop::def());
    cops.push(unused_block_argument::def());
    cops.push(unused_method_argument::def());
    cops.push(useless_access_modifier::def());
    cops.push(useless_assignment::def());
    cops.push(void::def());
}
