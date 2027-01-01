//! Adapted from RuboCop's `lint/mixed_regexp_capture_types.rb` (MIT, Copyright (c) Bozhidar
//! Batsov).

use crate::cops::support::regexp_tree::{Part, Regexp};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/MixedRegexpCaptureTypes", |_| {
        Ok(MixedRegexpCaptureTypes)
    })
}

struct MixedRegexpCaptureTypes;

impl Cop for MixedRegexpCaptureTypes {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Regexp])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let source = node.source();
        if !source.contains("(?<") && !source.contains("(?'") || node.has_interpolation() {
            return;
        }
        let Some(regexp) = Regexp::of(node, cx) else {
            return;
        };
        let has = |part| regexp.exprs().any(|expr| expr.part == part);
        if has(Part::Capture) && has(Part::Named) {
            let message = "Do not mix named captures and numbered captures in a Regexp literal.";
            cx.offense(node, message);
        }
    }
}
