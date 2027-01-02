//! Adapted from rubocop-performance's `performance/reverse_each.rb` (MIT, Copyright (c) 2012-26 Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Performance/ReverseEach", |_| Ok(ReverseEach))
}

struct ReverseEach;

impl Cop for ReverseEach {
    fn interests(&self) -> Interests {
        Interests::new().calls(&["each"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let is_reverse =
            |it: &Node<'_>| it.kind().is_call() && it.is_method("reverse") && !it.has_arguments();
        let Some(reverse) = node.receiver().filter(is_reverse) else {
            return;
        };
        let uses_value =
            |it: Node<'_>| it.is_assignment() || it.is_any(&[Kind::Send, Kind::Return]);
        if node.has_arguments() || node.ancestors().any(uses_value) {
            return;
        }
        if let (Some(start), Some(end)) = (reverse.selector(), node.selector()) {
            let at = Span::new(start.start, end.end);
            let message = "Use `reverse_each` instead of `reverse.each`.";
            cx.offense_with_fix(at, message, |fixer, _| fixer.replace(at, "reverse_each"));
        }
    }
}
