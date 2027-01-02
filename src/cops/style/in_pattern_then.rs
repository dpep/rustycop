//! Adapted from RuboCop's `style/in_pattern_then.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/InPatternThen", |_| Ok(InPatternThen)).min_ruby(2, 7)
}

struct InPatternThen;

impl Cop for InPatternThen {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::InPattern])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let semicolon = node
            .loc(Part::Begin)
            .filter(|_| !node.is_multiline() && !node.has_then() && node.body().is_some());
        let Some((semicolon, pattern)) = semicolon.zip(node.pattern()) else {
            return;
        };
        let pattern = alternatives(pattern).join(" | ");
        let message = format!("Do not use `in {pattern};`. Use `in {pattern} then` instead.");
        cx.offense_with_fix(semicolon, message, |fixer, _| {
            fixer.replace(semicolon, " then")
        });
    }
}

/// `a`, `b` and `c` of `a | b | c`, which is `(a | b) | c`
fn alternatives(pattern: Node<'_>) -> Vec<&str> {
    let mut sides = pattern.children();
    match (pattern.kind(), sides.next(), sides.next()) {
        (Kind::MatchAlt, Some(left), Some(right)) => {
            let mut alternatives = alternatives(left);
            alternatives.push(right.source());
            alternatives
        }
        _ => vec![pattern.source()],
    }
}
