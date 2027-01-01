//! RuboCop's `PercentLiteral`.

use crate::plugin::{Cx, Node, Part};

/// What a literal in percent syntax starts with, without the delimiter: `%w` or `%`.
pub fn percent_type<'a>(cx: &Cx<'a>, node: Node<'a>) -> Option<&'a str> {
    let opening = cx.text(node.loc(Part::Begin)?);
    let delimiter = opening.chars().next_back()?;
    opening
        .starts_with('%')
        .then(|| &opening[..opening.len() - delimiter.len_utf8()])
}
