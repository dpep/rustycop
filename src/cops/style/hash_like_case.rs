//! Adapted from RuboCop's `style/hash_like_case.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::min_branches_count::min_branches_count;
use crate::cops::support::recursive_literal::is_literal_throughout;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/HashLikeCase", |config| {
        let min_branches = min_branches_count(config)?;
        Ok(HashLikeCase { min_branches })
    })
}

struct HashLikeCase {
    min_branches: usize,
}

impl Cop for HashLikeCase {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Case])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if node.else_branch().is_some() || node.when_branches().count() < self.min_branches {
            return;
        }
        let mut first: Option<(Kind, Kind)> = None;
        let is_entry = |when: Node<'_>| {
            let mut conditions = when.conditions();
            let (Some(key), None) = (conditions.next(), conditions.next()) else {
                return false;
            };
            let Some(value) = when.body() else {
                return false;
            };
            let kinds = (key.kind(), value.kind());
            key.is_any(&[Kind::Str, Kind::Sym])
                && is_literal_throughout(value, Kind::is_basic_literal)
                && *first.get_or_insert(kinds) == kinds
        };
        if node.when_branches().all(is_entry) {
            cx.offense(node, "Consider replacing `case-when` with a hash lookup.");
        }
    }
}
