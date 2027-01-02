//! Adapted from rubocop-performance's `performance/map_compact.rb` (MIT, Copyright (c) 2012-26 Bozhidar Batsov).

use crate::cops::support::range_help::by_whole_lines_with_newline;
use crate::plugin::{Cop, CopDef, Cx, Interests, Node, Part, Pattern, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Performance/MapCompact", |_| Ok(MapCompact)).min_ruby(2, 7)
}

static MAP: Pattern = Pattern::new(
    "{$(call _ {:map :collect} (block_pass (sym _))) (block $(call _ {:map :collect}) (args ...) _)}",
);

struct MapCompact;

impl Cop for MapCompact {
    fn interests(&self) -> Interests {
        Interests::new().calls(&["compact"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(receiver) = node.receiver().filter(|_| !node.has_arguments()) else {
            return;
        };
        let Some(map) = MAP.captures::<Node>(receiver) else {
            return;
        };
        let (Some(name), Some(compact)) = (map.selector(), node.selector()) else {
            return;
        };
        let at = Span::new(name.start, compact.end);
        cx.offense_with_fix(at, "Use `filter_map` instead.", |fixer, cx| {
            fixer.replace(name, "filter_map");
            let line = cx.line(compact.start);
            // A call goes on in a line below.
            let goes_on = node.parent().is_some_and(|next| {
                next.selector().is_some() && next.is_dot() && next.last_line() != line
            });
            if node.is_multiline() && goes_on && cx.line(name.start) != line {
                fixer.remove(by_whole_lines_with_newline(cx, compact));
            } else {
                if let Some(dot) = node.loc(Part::Dot) {
                    fixer.remove(dot);
                }
                fixer.remove(compact);
            }
        });
    }
}
