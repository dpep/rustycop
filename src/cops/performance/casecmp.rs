//! Adapted from rubocop-performance's `performance/casecmp.rb` (MIT, Copyright (c) 2012-26 Bozhidar Batsov).

use crate::cops::support::util::only;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Performance/Casecmp", |_| Ok(Casecmp))
}

struct Casecmp;

impl Cop for Casecmp {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["==", "eql?", "!="])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let (Some(left), Some(right)) = (node.receiver(), only(node.arguments())) else {
            return;
        };
        let (is_left, is_right) = (changes_case(left), changes_case(right));
        if !is_left && !is_right {
            return;
        }
        let is_plain = |it: Node<'_>, changes_case: bool| changes_case && !it.has_arguments();
        let is_other = |it: Node<'_>, changes_case: bool| changes_case || is_string(it);
        let (string, other) = match (is_plain(left, is_left), is_plain(right, is_right)) {
            (true, true) => (left.receiver(), right.receiver()),
            (true, false) if is_other(right, is_right) => (left.receiver(), Some(right)),
            (false, true) if is_other(left, is_left) => (right.receiver(), Some(left)),
            _ => return,
        };
        let (Some(string), Some(other)) = (string, other) else {
            return cx.hand_over("RuboCop fails on a `downcase` without a receiver");
        };
        let bang = if node.is_method("!=") { "!" } else { "" };
        let (string, argument) = (string.source(), other.source());
        let prefer = match other.kind() != Kind::Send && other.loc_is(Part::End, ")") {
            true => format!("{bang}{string}.casecmp{argument}.zero?"),
            false => format!("{bang}{string}.casecmp({argument}).zero?"),
        };
        let message = format!("Use `{prefer}` instead of `{}`.", node.source());
        cx.offense_with_fix(node, message, |fixer, _| fixer.replace(node, prefer));
    }
}

fn changes_case(node: Node<'_>) -> bool {
    node.kind() == Kind::Send && (node.is_method("downcase") || node.is_method("upcase"))
}

/// Also one in parentheses
fn is_string(node: Node<'_>) -> bool {
    let is_str = |it: Node<'_>| it.kind() == Kind::Str;
    is_str(node) || node.kind() == Kind::Begin && only(node.children()).is_some_and(is_str)
}
