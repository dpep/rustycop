//! Adapted from RuboCop's `lint/duplicate_hash_key.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::duplication::repeated;
use crate::cops::support::recursive_literal::is_literal_throughout;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/DuplicateHashKey", |_config| Ok(DuplicateHashKey))
}

struct DuplicateHashKey;

impl Cop for DuplicateHashKey {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Hash])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if node.children().nth(1).is_none() {
            return;
        }
        let keys = node.pairs().filter_map(Node::key);
        let keys = keys.filter(|key| {
            key.kind() == Kind::Const || is_literal_throughout(*key, Kind::is_basic_literal)
        });
        for key in repeated(keys) {
            cx.offense(key, "Duplicated key in hash literal.");
        }
    }
}
