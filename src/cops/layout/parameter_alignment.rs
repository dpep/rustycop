//! Adapted from RuboCop's `layout/parameter_alignment.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::alignment::Alignment;
use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::lines::line_indentation;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

const ALIGN: &str = "Align the parameters of a method definition if they span more than one line.";
const INDENT: &str = "Use one level of indentation for parameters following the first line of a \
                      multi-line method definition.";

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/ParameterAlignment", |config| {
        let styles = [
            ("with_first_parameter", false),
            ("with_fixed_indentation", true),
        ];
        Ok(ParameterAlignment {
            alignment: Alignment::new(config),
            is_fixed: EnforcedStyle::new(config, &styles)?.chosen(),
        })
    })
}

struct ParameterAlignment {
    alignment: Alignment,
    /// One level from the line with the `def`.
    is_fixed: bool,
}

impl Cop for ParameterAlignment {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Def, Kind::Defs]).multiline()
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(keyword) = node
            .loc(Part::Keyword)
            .filter(|_| node.arguments().count() > 1)
        else {
            return;
        };
        let indentation = || line_indentation(cx, cx.line(keyword.start)) + self.alignment.width;
        let column = self.is_fixed.then(indentation);
        let message = if self.is_fixed { INDENT } else { ALIGN };
        self.alignment.check(node.arguments(), column, message, cx);
    }
}
