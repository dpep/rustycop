//! Adapted from RuboCop's `metrics/cyclomatic_complexity.rb` (MIT, Copyright (c) Bozhidar
//! Batsov).

use crate::cops::support::method_complexity::{MethodLimit, complexity, report};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Metrics/CyclomaticComplexity", |config| {
        Ok(CyclomaticComplexity(MethodLimit::new(config)?))
    })
}

struct CyclomaticComplexity(MethodLimit);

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
            | When
            | InPattern
            | And
            | Or
            | OrAsgn
            | AndAsgn
    )
}

impl Cop for CyclomaticComplexity {
    fn interests(&self) -> Interests {
        MethodLimit::interests()
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let max = self.0.max;
        let mut score = 0;
        let may_exceed = |body| {
            score = complexity(body, is_counted, |_| 1);
            f64::from(score) > max
        };
        let Some((name, _)) = self.0.method(node, may_exceed) else {
            return;
        };
        let max = max.trunc();
        let message = format!("Cyclomatic complexity for `{name}` is too high. [{score}/{max}]");
        report(node, score.into(), message, cx);
    }
}
