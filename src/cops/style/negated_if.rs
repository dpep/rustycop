//! Adapted from RuboCop's `style/negated_if.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::negative_conditional::{self, Form};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/NegatedIf", |config| {
        Ok(NegatedIf(Form::enforced(config)?))
    })
}

struct NegatedIf(Form);

impl Cop for NegatedIf {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::If])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if node.is_if() && self.0.has(node) {
            negative_conditional::check(node, cx);
        }
    }
}
