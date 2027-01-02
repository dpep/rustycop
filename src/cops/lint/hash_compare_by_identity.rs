//! Adapted from RuboCop's `lint/hash_compare_by_identity.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/HashCompareByIdentity", |_config| {
        Ok(HashCompareByIdentity)
    })
}

struct HashCompareByIdentity;

impl Cop for HashCompareByIdentity {
    fn interests(&self) -> Interests {
        Interests::new().calls(&["key?", "has_key?", "fetch", "[]", "[]="])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let is_id = |key: Node<'_>| {
            key.kind() == Kind::Send && key.is_method("object_id") && !key.has_arguments()
        };
        if node.first_argument().is_some_and(is_id) {
            let message = "Use `Hash#compare_by_identity` instead of using `object_id` for keys.";
            cx.offense(node, message);
        }
    }
}
