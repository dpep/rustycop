//! What several cops need, in files named after RuboCop's mixins.
// Written by script/cops.py.

pub mod alignment;
pub mod allowed_methods;
pub mod allowed_pattern;
pub mod allowed_receivers;
pub mod ast_with_comments;
pub mod check_line_breakable;
pub mod check_single_line_suitability;
pub mod code_length;
pub mod configurable_enforced_style;
pub mod empty_lines_around_body;
pub mod endless_method_rewriter;
pub mod hash_shorthand_syntax;
pub mod hash_transform_method;
pub mod ignored_node;
pub mod line_length_help;
pub mod lines;
pub mod magic_comment;
pub mod method_complexity;
pub mod min_body_length;
pub mod module_names;
pub mod name_similarity;
pub mod nil_methods;
pub mod parentheses;
pub mod parser_tokens;
pub mod preceding_following_alignment;
pub mod range_help;
pub mod reparsed_equivalence;
pub mod rescue_node;
pub mod space_after_punctuation;
pub mod space_before_punctuation;
pub mod statement_modifier;
pub mod string_literals_help;
pub mod trailing_comma;
pub mod unused_argument;
pub mod util;
