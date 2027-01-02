//! rubocop-ast's `recursive_literal?` and `recursive_basic_literal?`.

use crate::plugin::{Kind, Node};

/// A literal of these kinds, or made of them: in a collection, or with an operator.
pub fn is_literal_throughout(node: Node<'_>, is_literal: fn(Kind) -> bool) -> bool {
    use Kind::{And, Array, Begin, Dstr, Dsym, Erange, Hash, Irange, Or, Pair, Regexp, Xstr};
    let mut parts = node.children();
    match node.kind() {
        Kind::Send => {
            let operators = ["==", "===", "!=", "<=", ">=", ">", "<", "*", "!", "<=>"];
            node.method_name()
                .is_some_and(|name| operators.contains(&name))
                && parts.all(|part| is_literal_throughout(part, is_literal))
        }
        And | Or | Dstr | Xstr | Dsym | Array | Hash | Irange | Erange | Regexp | Begin | Pair => {
            parts.all(|part| is_literal_throughout(part, is_literal))
        }
        kind => is_literal(kind),
    }
}
