//! Adapted from RuboCop's `lint/duplicate_branch.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/DuplicateBranch", |config| {
        Ok(DuplicateBranch {
            ignores_literals: config.is_on("IgnoreLiteralBranches"),
            ignores_constants: config.is_on("IgnoreConstantBranches"),
            ignores_else: config.is_on("IgnoreDuplicateElseBranch"),
        })
    })
}

struct DuplicateBranch {
    ignores_literals: bool,
    ignores_constants: bool,
    ignores_else: bool,
}

impl Cop for DuplicateBranch {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::If, Kind::Case, Kind::CaseMatch, Kind::Rescue])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let has_one_branch = || !node.has_else() && !node.is_ternary();
        if node.kind() == Kind::If && (has_one_branch() || node.is_elsif()) {
            return;
        }
        let mut branches: Vec<Node<'a>> = node.branches().into_iter().flatten().collect();
        if branches.len() < 2 {
            return;
        }
        if self.ignores_else
            && branches.len() > 2
            && let Some(last) = branches.last()
            && last.parent().is_some_and(has_else)
        {
            branches.pop();
        }
        branches.retain(|branch| !self.is_ignored(*branch));
        for (place, branch) in branches.iter().enumerate() {
            let is_same = |before: &Node<'_>| before.same_code(*branch);
            if branches[..place].iter().any(is_same)
                && let Some(at) = place_of(*branch)
            {
                cx.offense(at, "Duplicate branch body detected.");
            }
        }
    }
}

impl DuplicateBranch {
    fn is_ignored(&self, branch: Node<'_>) -> bool {
        self.ignores_literals && self.is_literal(branch)
            || self.ignores_constants && branch.kind() == Kind::Const
    }

    /// `literal_branch?`
    fn is_literal(&self, branch: Node<'_>) -> bool {
        let is_simple = |part: Node<'_>| {
            part.kind().is_basic_literal()
                || part.kind() == Kind::Pair
                || part.kind() == Kind::Const && self.ignores_constants
        };
        let kind = branch.kind();
        kind.is_literal()
            && kind != Kind::Xstr
            && (kind.is_basic_literal() || branch.descendants().all(is_simple))
    }
}

fn has_else(node: Node<'_>) -> bool {
    node.is_any(&[Kind::If, Kind::Case, Kind::CaseMatch, Kind::Rescue]) && node.has_else()
}

/// `offense_range`
fn place_of(branch: Node<'_>) -> Option<Span> {
    let parent = branch.parent()?;
    if !parent.else_branch().is_some_and(|other| other.is(branch)) {
        Some(parent.span())
    } else if parent.is_ternary() {
        Some(branch.span())
    } else {
        parent.loc(Part::Else)
    }
}
