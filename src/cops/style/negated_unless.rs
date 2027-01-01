//! Adapted from RuboCop's `style/negated_unless.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::negative_conditional::{self, Form};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/NegatedUnless", |config| {
        Ok(NegatedUnless(Form::enforced(config)?))
    })
}

struct NegatedUnless(Form);

impl Cop for NegatedUnless {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::If])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if node.is_unless() && self.0.has(node) {
            negative_conditional::check(node, cx);
        }
    }
}
