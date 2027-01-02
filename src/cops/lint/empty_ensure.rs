//! Adapted from RuboCop's `lint/empty_ensure.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/EmptyEnsure", |_config| Ok(EmptyEnsure))
}

struct EmptyEnsure;

impl Cop for EmptyEnsure {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Ensure])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let keyword = node.loc(Part::Keyword);
        if let Some(keyword) = keyword.filter(|_| node.ensure_branch().is_none()) {
            let message = "Empty `ensure` block detected.";
            cx.offense_with_fix(keyword, message, |fixer, _| fixer.remove(keyword));
        }
    }
}
