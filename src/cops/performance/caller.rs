//! Adapted from rubocop-performance's `performance/caller.rb` (MIT, Copyright (c) 2012-26 Bozhidar Batsov).

use crate::cops::support::util::only;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Literal, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Performance/Caller", |_| Ok(Caller))
}

struct Caller;

impl Cop for Caller {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["first", "[]"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let is_caller =
            |it: &Node<'_>| it.is_command("caller") || it.is_command("caller_locations");
        let Some(caller) = node.receiver().filter(is_caller) else {
            return;
        };
        let (frame, skipped) = (only(node.arguments()), only(caller.arguments()));
        if node.has_arguments() != frame.is_some()
            || caller.has_arguments() != skipped.is_some()
            || frame.is_some() != node.is_method("[]")
        {
            return;
        }
        let mut number = if skipped.is_none() { 1 } else { 0 };
        for part in [frame, skipped].into_iter().flatten() {
            number += match part.value() {
                Some(Literal::Int(part)) => i128::from(part),
                _ if part.kind() == Kind::Int => {
                    return cx.hand_over("the frame is an integer past 64 bits");
                }
                _ => return,
            };
        }
        let name = caller.method_name().unwrap_or_default();
        let prefer = format!("{name}({number}..{number}).first");
        let message = format!("Use `{prefer}` instead of `{}`.", node.source());
        cx.offense_with_fix(node, message, |fixer, _| fixer.replace(node, prefer));
    }
}
