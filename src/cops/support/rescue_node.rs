//! RuboCop's `RescueNode`.

use crate::plugin::{Cx, Kind, Node, Part, Span};

/// `a rescue b`, given its `resbody`. The tree is the same as for a `rescue`
/// clause, which comes after the end of a statement.
pub fn is_rescue_modifier(cx: &Cx<'_>, resbody: Node<'_>) -> bool {
    let Some(keyword) = resbody.loc(Part::Keyword) else {
        return false;
    };
    let rescue = resbody
        .parent()
        .filter(|parent| parent.kind() == Kind::Rescue);
    let Some(body) = rescue.and_then(Node::body) else {
        return false;
    };
    let between = cx.text(Span::new(body.span().end, keyword.start));
    let mut before = None;
    !between.bytes().any(|byte| {
        let before = before.replace(byte);
        byte == b';' || byte == b'\n' && before != Some(b'\\')
    })
}
