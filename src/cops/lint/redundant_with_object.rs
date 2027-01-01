//! Adapted from RuboCop's `lint/redundant_with_object.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Literal, Node, Part, Slot, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/RedundantWithObject", |_config| {
        Ok(RedundantWithObject)
    })
}

struct RedundantWithObject;

impl Cop for RedundantWithObject {
    fn interests(&self) -> Interests {
        Interests::new().blocks_of(&["each_with_object", "with_object"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(call) = node.send_node() else {
            return;
        };
        let Some(selector) = call.selector() else {
            return;
        };
        if call.arguments().count() != 1 || !takes_element_alone(node) {
            return;
        }
        let at = Span::new(selector.start, call.span().end);
        if call.is_method("each_with_object") {
            let message = "Use `each` instead of `each_with_object`.";
            cx.offense_with_fix(at, message, |fixer, _| fixer.replace(at, "each"));
            return;
        }
        let Some(dot) = call.loc(Part::Dot) else {
            return cx.hand_over("RuboCop's correction fails without a receiver");
        };
        cx.offense_with_fix(at, "Remove redundant `with_object`.", |fixer, _| {
            fixer.remove(at);
            fixer.remove(dot);
        });
    }
}

fn takes_element_alone(block: Node<'_>) -> bool {
    match block.kind() {
        Kind::Block => {
            let first = block.first_argument();
            first.is_some_and(|it| it.kind() == Kind::Arg && it.right_sibling().is_none())
        }
        Kind::Numblock => {
            let is_one = |slot| matches!(slot, Slot::Value(Literal::Int(1)));
            block.slots().any(is_one)
        }
        _ => true,
    }
}
