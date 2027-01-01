//! Adapted from RuboCop's `lint/float_out_of_range.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Literal, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/FloatOutOfRange", |_| Ok(FloatOutOfRange))
}

struct FloatOutOfRange;

impl Cop for FloatOutOfRange {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Float])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(Literal::Float(value)) = node.value() else {
            return;
        };
        let has_digit = || node.source().contains(|c| matches!(c, '1'..='9'));
        if value.is_infinite() || value == 0.0 && has_digit() {
            cx.offense(node, "Float out of range.");
        }
    }
}
