//! RuboCop's `PatternMatchingHelp`.

use crate::plugin::{Kind, Node};

/// `in_pattern?`: a pattern can have `-> { }` but not a call with arguments.
pub fn is_in_pattern(node: Node<'_>) -> bool {
    use Kind::*;
    let mut child = node;
    for around in node.ancestors() {
        match around.kind() {
            InPattern => return around.pattern().is_some_and(|pattern| pattern.is(child)),
            MatchPattern | MatchPatternP => {
                return around.child(1).is_some_and(|pattern| pattern.is(child));
            }
            ArrayPattern | ArrayPatternWithTail | Begin | ConstPattern | FindPattern
            | HashPattern | MatchAlt | MatchAs | Pair => child = around,
            _ => return false,
        }
    }
    false
}
