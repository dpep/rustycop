//! Adapted from RuboCop's `layout/space_inside_percent_literal_delimiters.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::percent_literal::percent_type;
use crate::cops::support::range_help::contents;
use crate::cops::support::source_lines::is_blank;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/SpaceInsidePercentLiteralDelimiters", |_| {
        Ok(SpaceInsidePercentLiteralDelimiters)
    })
}

struct SpaceInsidePercentLiteralDelimiters;

impl Cop for SpaceInsidePercentLiteralDelimiters {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Array, Kind::Xstr])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let is_checked = match percent_type(cx, node) {
            Some("%i" | "%I" | "%w" | "%W") => node.kind() == Kind::Array,
            Some("%x") => node.kind() == Kind::Xstr,
            _ => false,
        };
        let Some(inside) = contents(node).filter(|inside| is_checked && !inside.is_empty()) else {
            return;
        };
        let text = cx.text(inside);
        if is_blank(text) {
            report(inside, cx);
        }
        if cx.line(inside.start) != cx.line(inside.end) {
            return;
        }
        let before = text.len() - text.trim_start_matches(' ').len();
        let rest = text.trim_end_matches(' ');
        // The first of them belongs to the item, after a backslash.
        let kept = rest.len() + usize::from(rest.ends_with('\\') && rest.len() < text.len());
        let (start, end) = (inside.start, inside.end);
        for space in [
            Span::new(start, start + before as u32),
            Span::new(start + kept as u32, end),
        ] {
            if !space.is_empty() {
                report(space, cx);
            }
        }
    }
}

fn report(space: Span, cx: &mut Cx<'_>) {
    let message = "Do not use spaces inside percent literal delimiters.";
    cx.offense_with_fix(space, message, |fixer, _| fixer.remove(space));
}
