//! Adapted from RuboCop's `style/hash_transform_values.rb` (MIT, Copyright (c) Bozhidar
//! Batsov).

use crate::cops::support::hash_transform_method::{self, Transform};
use crate::plugin::{Cop, CopDef, Cx, Interests, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/HashTransformValues", |config| {
        Ok(HashTransformValues {
            has_to_h_block: config.target_ruby() >= (2, 6),
        })
    })
    .min_ruby(2, 4)
}

struct HashTransformValues {
    has_to_h_block: bool,
}

impl Cop for HashTransformValues {
    fn interests(&self) -> Interests {
        hash_transform_method::interests()
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        hash_transform_method::check(node, Transform::Values, self.has_to_h_block, cx);
    }
}
