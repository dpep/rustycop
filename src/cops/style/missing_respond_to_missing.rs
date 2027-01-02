//! Adapted from RuboCop's `style/missing_respond_to_missing.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/MissingRespondToMissing", |_config| {
        Ok(MissingRespondToMissing)
    })
}

struct MissingRespondToMissing;

impl Cop for MissingRespondToMissing {
    fn interests(&self) -> Interests {
        Interests::new().kinds(Kind::ANY_DEF)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if !node.is_method("method_missing") {
            return;
        }
        let scope = |it: Node<'a>| {
            it.ancestors()
                .find(|it| it.is_any(&[Kind::Class, Kind::Module, Kind::Sclass]))
        };
        let own = scope(node);
        let has_partner = own.or(node.parent()).is_some_and(|around| {
            around.descendants().any(|it| {
                it.kind() == node.kind()
                    && it.is_method("respond_to_missing?")
                    && scope(it).map(Node::id) == own.map(Node::id)
            })
        });
        if !has_partner {
            cx.offense(
                node,
                "When using `method_missing`, define `respond_to_missing?`.",
            );
        }
    }
}
