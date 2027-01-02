//! Adapted from RuboCop's `lint/duplicate_set_element.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::duplication::repeated;
use crate::cops::support::util::sent_to;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/DuplicateSetElement", |_| Ok(DuplicateSetElement))
}

struct DuplicateSetElement;

impl Cop for DuplicateSetElement {
    fn interests(&self) -> Interests {
        Interests::new()
            .consts(&["Set", "SortedSet"])
            .calls(&["to_set"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let call = match node.kind() {
            Kind::Const => sent_to(node),
            _ => Some(node),
        };
        let Some((call, elements)) = call.and_then(|call| Some((call, elements(call)?))) else {
            return;
        };
        let is_constant = |it: &Node<'_>| {
            it.is_literal() || it.kind() == Kind::Const || it.is_any(Kind::VARIABLE)
        };
        let repeated = repeated(elements.iter().copied().filter(is_constant));
        if repeated.is_empty() {
            return;
        }
        let class = call.receiver().and_then(Node::const_name);
        let class = class.unwrap_or_else(|| "Set".to_owned());
        for pair in elements.windows(2) {
            let (before, element) = (pair[0], pair[1]);
            if repeated.iter().any(|it| it.is(element)) {
                let message = format!("Remove the duplicate element in {class}.");
                cx.offense_with_fix(element, message, |fixer, _| {
                    fixer.remove(Span::new(before.span().end, element.span().end));
                });
            }
        }
    }
}

/// `set_init_elements`
fn elements(node: Node<'_>) -> Option<Vec<Node<'_>>> {
    let receiver = node.receiver()?;
    if node.is_method("to_set") {
        return (receiver.kind() == Kind::Array && !node.has_arguments())
            .then(|| receiver.children().collect());
    }
    if !receiver.is_global_const("Set") && !receiver.is_global_const("SortedSet") {
        return None;
    }
    if node.is_method("[]") {
        return Some(node.arguments().collect());
    }
    let mut arguments = node.arguments();
    if !node.is_method("new") {
        return None;
    }
    let array = arguments.next().filter(|it| it.kind() == Kind::Array)?;
    arguments
        .next()
        .is_none()
        .then(|| array.children().collect())
}
