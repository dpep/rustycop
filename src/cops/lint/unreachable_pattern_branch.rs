//! Adapted from RuboCop's `lint/unreachable_pattern_branch.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/UnreachablePatternBranch", |_| {
        Ok(UnreachablePatternBranch)
    })
    .min_ruby(2, 7)
}

struct UnreachablePatternBranch;

impl Cop for UnreachablePatternBranch {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::CaseMatch])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let mut branches = node.in_pattern_branches();
        let matches_all =
            |it: Node<'_>| it.pattern().is_some_and(is_catch_all) && it.place(1).is_none();
        if !branches.any(matches_all) {
            return;
        }
        for branch in branches {
            cx.offense(branch, "Unreachable `in` pattern branch detected.");
        }
        if let Some(keyword) = node.loc(Part::Else) {
            cx.offense(keyword, "Unreachable `else` branch detected.");
        }
    }
}

fn is_catch_all(pattern: Node<'_>) -> bool {
    match pattern.kind() {
        Kind::MatchVar => true,
        Kind::MatchAs | Kind::Begin => pattern.first_child().is_some_and(is_catch_all),
        Kind::MatchAlt => pattern.children().any(is_catch_all),
        _ => false,
    }
}
