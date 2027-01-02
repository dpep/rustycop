//! Adapted from RuboCop's `layout/begin_end_alignment.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::alignment::Alignment;
use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::end_keyword_alignment::{check_end, start_line_span};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/BeginEndAlignment", |config| {
        let styles = [("start_of_line", true), ("begin", false)];
        Ok(BeginEndAlignment {
            alignment: Alignment::new(config),
            with_line: EnforcedStyle::of(config, "EnforcedStyleAlignWith", &styles)?,
        })
    })
}

struct BeginEndAlignment {
    alignment: Alignment,
    /// With the code that the line starts with, rather than the `begin`.
    with_line: EnforcedStyle<bool>,
}

impl Cop for BeginEndAlignment {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Kwbegin])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(begin) = node.loc(Part::Begin) else {
            return;
        };
        let line = start_line_span(node, cx);
        check_end(
            node,
            &self.with_line,
            &[(false, begin), (true, line)],
            cx,
            |fixer, end, cx| {
                let base = if self.with_line.chosen() { line } else { begin };
                self.alignment
                    .align_end(fixer, end, cx.column(base.start), cx);
            },
        );
    }
}
