//! Adapted from RuboCop's `style/select_by_kind.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::select_by::{checked_class, is_on_hash, report};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/SelectByKind", |_| Ok(SelectByKind))
}

struct SelectByKind;

impl Cop for SelectByKind {
    fn interests(&self) -> Interests {
        Interests::new().blocks_of(&["select", "filter", "find_all", "reject"])
    }

    fn on_node<'a>(&self, block: Node<'a>, cx: &mut Cx<'a>) {
        let Some(body) = block.body().filter(|it| it.kind() == Kind::Send) else {
            return;
        };
        let is_negated = body.is_method("!") && !body.has_arguments();
        let check = if is_negated {
            body.receiver()
        } else {
            Some(body)
        };
        let class = check.and_then(|it| checked_class(block, it, &["is_a?", "kind_of?"]));
        if let Some(class) = class.filter(|_| !is_on_hash(block)) {
            report(block, is_negated, class, "kind check", cx);
        }
    }
}
