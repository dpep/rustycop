//! Adapted from RuboCop's `lint/redundant_dir_glob_sort.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::range_help::{Side, Space, with_surrounding_space};
use crate::cops::support::util::is_space;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/RedundantDirGlobSort", |_| Ok(RedundantDirGlobSort)).min_ruby(3, 0)
}

struct RedundantDirGlobSort;

impl Cop for RedundantDirGlobSort {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["sort"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if !node.receiver().is_some_and(is_sorted) || has_comparator(node) {
            return;
        }
        let Some((dot, selector)) = node.loc(Part::Dot).zip(node.selector()) else {
            return;
        };
        cx.offense_with_fix(selector, "Remove redundant `sort`.", |fixer, cx| {
            let at = dot.to(selector);
            let mut lines = cx.line(at.start)..=cx.line(at.end);
            if lines.any(|line| cx.comment_on_line(line).is_some()) {
                fixer.remove(dot);
                fixer.remove(selector);
            } else {
                fixer.remove(removal_range(at, cx));
            }
        });
    }
}

/// `Dir.glob(pattern)` or `Dir[pattern]`. With several patterns, each has its own order.
fn is_sorted(glob: Node<'_>) -> bool {
    let is_dir = |it: Node<'_>| it.kind() == Kind::Const && it.name() == Some("Dir");
    let mut arguments = glob.arguments();
    let first = arguments.next();
    glob.receiver().is_some_and(is_dir)
        && matches!(glob.method_name(), Some("glob" | "[]"))
        && !first.is_some_and(|it| it.kind() == Kind::Splat)
        && arguments.is_empty()
}

fn has_comparator(node: Node<'_>) -> bool {
    let in_block = node.parent().is_some_and(|it| it.kind().is_any_block());
    in_block
        || node
            .last_argument()
            .is_some_and(|it| it.kind() == Kind::BlockPass)
}

/// With the space before it, unless that puts code after a comment
fn removal_range(at: Span, cx: &Cx<'_>) -> Span {
    let left = Space {
        side: Side::Left,
        ..Space::default()
    };
    let wide = with_surrounding_space(cx, at, left);
    let comment = cx.comment_on_line(cx.line(wide.start));
    let line = cx.source().line_span(cx.line(at.end));
    let rest = cx.text(Span::new(at.end, line.end));
    let is_joined = comment.is_some_and(|it| it.span.end == wide.start)
        && !rest.trim_matches(is_space).is_empty();
    if is_joined { at } else { wide }
}
