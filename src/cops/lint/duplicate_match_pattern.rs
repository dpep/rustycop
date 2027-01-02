//! Adapted from RuboCop's `lint/duplicate_match_pattern.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::util::inspect;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};
use std::collections::HashSet;

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/DuplicateMatchPattern", |_| Ok(DuplicateMatchPattern)).min_ruby(2, 7)
}

struct DuplicateMatchPattern;

impl Cop for DuplicateMatchPattern {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::CaseMatch])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let mut before = HashSet::new();
        for branch in node.in_pattern_branches() {
            let Some(pattern) = branch.pattern() else {
                continue;
            };
            if !before.insert(identity(pattern, branch)) {
                cx.offense(pattern, "Duplicate `in` pattern detected.");
            }
        }
    }
}

/// `pattern_identity`. The order of alternatives and of a hash's keys means nothing.
fn identity(pattern: Node<'_>, branch: Node<'_>) -> String {
    let mut identity = match pattern.kind() {
        Kind::HashPattern | Kind::MatchAlt => {
            let mut parts: Vec<&str> = pattern.children().map(Node::source).collect();
            parts.sort_unstable();
            let parts: Vec<String> = parts.into_iter().map(inspect).collect();
            format!("[{}]", parts.join(", "))
        }
        _ => pattern.source().to_owned(),
    };
    if let Some(guard) = branch.place(1) {
        identity.push_str(guard.source());
    }
    identity
}
