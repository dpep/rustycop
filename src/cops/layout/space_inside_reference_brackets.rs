//! Adapted from RuboCop's `layout/space_inside_reference_brackets.rb` (MIT, Copyright (c)
//! Bozhidar Batsov).

use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::surrounding_space::{Delimiters, SurroundingSpace};
use crate::cops::support::util::is_space;
use crate::plugin::{Cop, CopDef, Cx, Interests, Node, Part, Span, Value};

const SPACE: SurroundingSpace = SurroundingSpace {
    place: "inside reference brackets",
};

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/SpaceInsideReferenceBrackets", |config| {
        let styles = [("no_space", false), ("space", true)];
        let empty = config.get("EnforcedStyleForEmptyBrackets");
        Ok(SpaceInsideReferenceBrackets {
            wants_space: EnforcedStyle::new(config, &styles)?.chosen(),
            wants_space_in_empty: match empty.and_then(Value::as_str) {
                Some("space") => Some(true),
                Some("no_space") => Some(false),
                _ => None,
            },
        })
    })
}

struct SpaceInsideReferenceBrackets {
    wants_space: bool,
    wants_space_in_empty: Option<bool>,
}

impl Cop for SpaceInsideReferenceBrackets {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["[]", "[]="])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        // `a.[](1)` has no brackets.
        let brackets = node.selector().filter(|_| node.loc(Part::Dot).is_none());
        let Some(brackets) = brackets.filter(|at| cx.text(*at).starts_with('[')) else {
            return;
        };
        let at = Delimiters {
            left: Span::new(brackets.start, brackets.start + 1),
            right: Span::new(brackets.end - 1, brackets.end),
        };
        let inside = cx.text(Span::new(at.left.end, at.right.start));
        if inside.chars().all(|c| is_space(c) || c == '\\') {
            if let Some(wants_space) = self.wants_space_in_empty {
                SPACE.empty_offenses(wants_space, at, cx);
            }
        } else if node.is_single_line() {
            match self.wants_space {
                true => SPACE.space_offenses(node, at, (false, false), cx),
                false => SPACE.no_space_offenses(node, at, (false, false), cx),
            }
        }
    }
}
