//! Adapted from rubocop-performance's `performance/array_semi_infinite_range_slice.rb` (MIT, Copyright (c) 2012-26 Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Literal, Node, Pattern};

pub(crate) fn def() -> CopDef {
    CopDef::new("Performance/ArraySemiInfiniteRangeSlice", |_| {
        Ok(ArraySemiInfiniteRangeSlice)
    })
    .min_ruby(2, 7)
}

static SLICE: Pattern = Pattern::new(
    "(call $!any_str {:[] :slice} ${(range nil? (int positive?)) (range (int positive?) nil?)})",
);

struct ArraySemiInfiniteRangeSlice;

impl Cop for ArraySemiInfiniteRangeSlice {
    fn interests(&self) -> Interests {
        Interests::new().calls(&["[]", "slice"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let first = node.first_argument();
        if !first.is_some_and(|it| it.is_any(&[Kind::Irange, Kind::Erange])) {
            return;
        }
        let Some((receiver, range)) = SLICE.captures::<(Option<Node>, Node)>(node) else {
            return;
        };
        let (method, bound) = match range.range_begin() {
            Some(begin) => ("drop", Some(begin)),
            None => ("take", range.range_end()),
        };
        let current = node.method_name().unwrap_or_default();
        let message = format!("Use `{method}` instead of `{current}` with semi-infinite range.");
        cx.offense_with_fix(node, message, |fixer, cx| {
            let Some(receiver) = receiver else {
                return cx.hand_over("RuboCop fails on a `slice` without a receiver");
            };
            let count = match bound.and_then(Node::value) {
                Some(Literal::Int(count)) => count,
                _ => return cx.hand_over("the range has an integer past 64 bits"),
            };
            let is_one_more = method == "take" && range.kind() == Kind::Irange;
            let count = i128::from(count) + i128::from(is_one_more);
            fixer.replace(node, format!("{}.{method}({count})", receiver.source()));
        });
    }
}
