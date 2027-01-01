//! Arguments that nothing reads: RuboCop's `UnusedArgument` and `UnusedArgCorrector`.
//!
//! Adapted from RuboCop's `mixin/unused_argument.rb` and
//! `correctors/unused_arg_corrector.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cx, Fixer, Kind, Node, Span, Variable};

pub fn is_unused(variable: Variable<'_>) -> bool {
    !variable.is_referenced() && !variable.should_be_unused()
}

/// Removes a `&block`, and puts a `_` before the name of others. A keyword argument
/// stays, because callers name it.
pub fn fix(variable: Variable<'_>, fixer: &mut Fixer, cx: &Cx<'_>) {
    let argument = variable.declaration();
    if argument.kind() == Kind::Blockarg {
        fixer.remove(with_comma_and_space_before(argument, cx));
    } else if !variable.is_keyword_argument() {
        // What is between `*` and the name comes along.
        let after_star = match argument.kind() {
            Kind::Optarg => variable.name(),
            _ => argument.source().trim_start_matches('*'),
        };
        fixer.replace(variable.name_span(), format!("_{after_star}"));
    }
}

/// The blanks before it, the newlines before those, and then the commas.
fn with_comma_and_space_before(argument: Node<'_>, cx: &Cx<'_>) -> Span {
    let at = argument.span();
    let before = &cx.source().text()[..at.start as usize];
    let before = before.trim_end_matches([' ', '\t']).trim_end_matches('\n');
    Span::new(before.trim_end_matches(',').len() as u32, at.end)
}
