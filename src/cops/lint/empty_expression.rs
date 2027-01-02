//! Adapted from RuboCop's `lint/empty_expression.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/EmptyExpression", |_config| Ok(EmptyExpression))
}

struct EmptyExpression;

impl Cop for EmptyExpression {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Begin])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if node.first_child().is_none() {
            cx.offense(node, "Avoid empty expressions.");
        }
    }
}
