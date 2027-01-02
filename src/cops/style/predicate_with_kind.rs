//! Adapted from RuboCop's `style/predicate_with_kind.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::select_by::{checked_class, from_name};
use crate::plugin::{Cop, CopDef, Cx, Interests, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/PredicateWithKind", |_| Ok(PredicateWithKind))
}

struct PredicateWithKind;

impl Cop for PredicateWithKind {
    fn interests(&self) -> Interests {
        Interests::new().blocks_of(&["any?", "all?", "none?", "one?"])
    }

    fn on_node<'a>(&self, block: Node<'a>, cx: &mut Cx<'a>) {
        let methods = ["is_a?", "kind_of?", "instance_of?"];
        let class = block
            .body()
            .and_then(|it| checked_class(block, it, &methods));
        let (Some(class), Some(method)) = (class, block.method_name()) else {
            return;
        };
        let prefer = format!("{method}({})", class.source());
        let message = format!("Prefer `{prefer}` to `{method} {{ ... }}` with a kind check.");
        cx.offense_with_fix(block, message, |fixer, _| {
            if let Some(at) = from_name(block) {
                fixer.replace(at, prefer);
            }
        });
    }
}
