//! Adapted from rubocop-performance's `performance/bind_call.rb` (MIT, Copyright (c) 2012-26 Bozhidar Batsov).

use crate::cops::support::range_help::from_selector;
use crate::cops::support::util::only;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Performance/BindCall", |_| Ok(BindCall)).min_ruby(2, 7)
}

struct BindCall;

impl Cop for BindCall {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["call"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let is_bind = |it: &Node<'_>| it.kind() == Kind::Send && it.is_method("bind");
        let Some(bind) = node.receiver().filter(is_bind) else {
            return;
        };
        let (Some(bound), Some(at)) = (only(bind.arguments()), from_selector(bind, node)) else {
            return;
        };
        let bound = bound.source();
        let arguments: Vec<&str> = node.arguments().map(Node::source).collect();
        let arguments = arguments.join(", ");
        let comma = if arguments.is_empty() { "" } else { ", " };
        let prefer = format!("bind_call({bound}{comma}{arguments})");
        let message = format!("Use `{prefer}` instead of `bind({bound}).call({arguments})`.");
        cx.offense_with_fix(at, message, |fixer, _| fixer.replace(at, prefer));
    }
}
