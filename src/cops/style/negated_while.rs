//! Adapted from RuboCop's `style/negated_while.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::negative_conditional;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/NegatedWhile", |_config| Ok(NegatedWhile))
}

struct NegatedWhile;

impl Cop for NegatedWhile {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::While, Kind::Until])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        negative_conditional::check(node, cx);
    }
}
