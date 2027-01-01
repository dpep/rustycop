//! Adapted from RuboCop's `metrics/perceived_complexity.rb` (MIT, Copyright (c) Bozhidar
//! Batsov).

use crate::cops::support::method_complexity::{MethodLimit, complexity, report};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Metrics/PerceivedComplexity", |config| {
        Ok(PerceivedComplexity(MethodLimit::new(config)?))
    })
}

struct PerceivedComplexity(MethodLimit);

fn is_counted(kind: Kind) -> bool {
    use Kind::*;
    matches!(
        kind,
        If | While
            | Until
            | For
            | Csend
            | Block
            | BlockPass
            | Rescue
            | Case
            | CaseMatch
            | And
            | Or
            | OrAsgn
            | AndAsgn
    )
}

impl Cop for PerceivedComplexity {
    fn interests(&self) -> Interests {
        MethodLimit::interests()
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let max = self.0.max;
        let mut score = 0;
        let may_exceed = |body| {
            score = complexity(body, is_counted, score_of);
            f64::from(score) > max
        };
        let Some((name, _)) = self.0.method(node, may_exceed) else {
            return;
        };
        let max = max.trunc();
        let message = format!("Perceived complexity for `{name}` is too high. [{score}/{max}]");
        report(node, score.into(), message, cx);
    }
}

fn score_of(node: Node<'_>) -> u32 {
    match node.kind() {
        Kind::If if node.has_else() && !node.is_elsif() => 2,
        Kind::Case => {
            let in_else = usize::from(node.else_branch().is_some());
            let branches = (node.when_branches().count() + in_else) as u32;
            if node.condition().is_none() {
                return branches;
            }
            (f64::from(branches) * 0.2 + 0.8).round() as u32
        }
        Kind::CaseMatch => {
            let score = |branch| if is_simple(branch) { 0.2 } else { 1.0 };
            let branches: f64 = node.in_pattern_branches().map(score).sum();
            let in_else = if node.else_branch().is_some() {
                0.2
            } else {
                0.0
            };
            (branches + in_else).round() as u32
        }
        _ => 1,
    }
}

/// An `in` without a guard, for a literal or a constant.
fn is_simple(branch: Node<'_>) -> bool {
    let pattern = branch.pattern().filter(|_| branch.place(1).is_none());
    pattern.is_some_and(|pattern| pattern.is_literal() || pattern.kind() == Kind::Const)
}
