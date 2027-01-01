//! Adapted from RuboCop's `lint/unreachable_loop.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::allowed_pattern::AllowedPatterns;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

/// `enumerable_method?` and `enumerator_method?` in a RuboCop process on Ruby 3.4, and
/// `loop`. Sorted, without those that start with `each_`.
#[rustfmt::skip]
const LOOP_METHODS: [&str; 64] = [
    "all?", "any?", "chain", "chunk", "chunk_while", "collect", "collect_concat", "compact",
    "count", "cycle", "detect", "downto", "drop", "drop_while", "each", "entries", "filter",
    "filter_map", "find", "find_all", "find_index", "first", "flat_map", "grep", "grep_v",
    "group_by", "include?", "inject", "lazy", "loop", "map", "map!", "max", "max_by", "member?",
    "min", "min_by", "minmax", "minmax_by", "none?", "one?", "partition", "reduce", "reject",
    "reject!", "reverse_each", "select", "select!", "slice_after", "slice_before", "slice_when",
    "sort", "sort_by", "sum", "take", "take_while", "tally", "times", "to_a", "to_h", "to_set",
    "uniq", "upto", "zip",
];

const LEAVING_METHODS: [&str; 6] = ["raise", "fail", "throw", "exit", "exit!", "abort"];

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/UnreachableLoop", |config| {
        let allowed = AllowedPatterns::new(config)?;
        Ok(UnreachableLoop { allowed })
    })
}

struct UnreachableLoop {
    allowed: AllowedPatterns,
}

impl Cop for UnreachableLoop {
    fn interests(&self) -> Interests {
        Interests::new().kinds(Kind::LOOP).kinds(Kind::ANY_BLOCK)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(body) = node.body() else {
            return;
        };
        if node.kind().is_any_block() && !has_loop_name(node) {
            return;
        }
        let breaks = if body.kind() == Kind::Begin {
            body.children().find(|&statement| self.breaks(statement))
        } else {
            Some(body).filter(|&body| self.breaks(body))
        };
        if let Some(breaks) = breaks
            && !self.may_continue_before(breaks)
            && !may_continue_instead(breaks)
            && (!node.kind().is_any_block() || self.is_loop(node))
        {
            cx.offense(node, "This loop will have at most one iteration.");
        }
    }
}

impl UnreachableLoop {
    fn is_loop(&self, node: Node<'_>) -> bool {
        node.kind().is_any_block()
            && has_loop_name(node)
            && !node
                .send_node()
                .is_some_and(|call| self.allowed.allow(call.source()))
    }

    /// `break_statement?`
    fn breaks(&self, node: Node<'_>) -> bool {
        let breaks_too = |branch: Option<Node<'_>>| branch.is_some_and(|b| self.breaks(b));
        match node.kind() {
            Kind::Return | Kind::Break => true,
            Kind::Send => {
                let receiver = node.receiver();
                receiver.is_none_or(|on| on.is_global_const("Kernel"))
                    && LEAVING_METHODS.contains(&node.method_name().unwrap_or_default())
            }
            Kind::Begin | Kind::Kwbegin => {
                let breaks = node.children().find(|&statement| self.breaks(statement));
                breaks.is_some_and(|breaks| !self.may_continue_before(breaks))
            }
            Kind::If => breaks_too(node.if_branch()) && breaks_too(node.else_branch()),
            Kind::Case | Kind::CaseMatch => {
                let branches = node.children();
                let mut branches = branches.filter(|b| b.is_any(&[Kind::When, Kind::InPattern]));
                breaks_too(node.else_branch()) && branches.all(|branch| breaks_too(branch.body()))
            }
            _ => false,
        }
    }

    /// `preceded_by_continue_statement?`. Like RuboCop's, it doesn't see a `next` that
    /// is a statement itself.
    fn may_continue_before(&self, breaks: Node<'_>) -> bool {
        breaks.left_siblings().any(|sibling| {
            sibling.descendants().any(is_continue)
                && !Kind::LOOP.contains(&sibling.kind())
                && !self.is_loop(sibling)
        })
    }
}

/// `break unless a or next`
fn may_continue_instead(breaks: Node<'_>) -> bool {
    let or = breaks.descendants().filter(|node| node.kind() == Kind::Or);
    or.last().and_then(Node::rhs).is_some_and(is_continue)
}

fn is_continue(node: Node<'_>) -> bool {
    matches!(node.kind(), Kind::Next | Kind::Redo)
}

fn has_loop_name(block: Node<'_>) -> bool {
    block
        .method_name()
        .is_some_and(|name| name.starts_with("each_") || LOOP_METHODS.binary_search(&name).is_ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_can_be_searched() {
        assert!(LOOP_METHODS.is_sorted());
    }
}
