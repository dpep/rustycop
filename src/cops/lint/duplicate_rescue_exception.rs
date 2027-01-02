//! Adapted from RuboCop's `lint/duplicate_rescue_exception.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::duplication::repeated;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/DuplicateRescueException", |_config| {
        Ok(DuplicateRescueException)
    })
}

struct DuplicateRescueException;

impl Cop for DuplicateRescueException {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Rescue])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        for exception in repeated(node.resbody_branches().flat_map(Node::exceptions)) {
            cx.offense(exception, "Duplicate `rescue` exception detected.");
        }
    }
}
