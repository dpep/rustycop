//! Adapted from RuboCop's `style/numbered_parameters.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/NumberedParameters", |config| {
        let styles = [("allow_single_line", true), ("disallow", false)];
        let allows_single_line = EnforcedStyle::new(config, &styles)?.chosen();
        Ok(NumberedParameters { allows_single_line })
    })
    .min_ruby(2, 7)
}

struct NumberedParameters {
    allows_single_line: bool,
}

impl Cop for NumberedParameters {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Numblock])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if !self.allows_single_line {
            cx.offense(node, "Avoid using numbered parameters.");
        } else if node.is_multiline() {
            cx.offense(
                node,
                "Avoid using numbered parameters for multi-line blocks.",
            );
        }
    }
}
