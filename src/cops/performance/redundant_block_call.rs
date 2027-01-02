//! Adapted from rubocop-performance's `performance/redundant_block_call.rb` (MIT, Copyright (c) 2012-26 Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Performance/RedundantBlockCall", |_| Ok(RedundantBlockCall))
}

struct RedundantBlockCall;

impl Cop for RedundantBlockCall {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Def, Kind::Defs])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let last = node.args().and_then(|it| it.children().last());
        let block = last.filter(|it| it.kind() == Kind::Blockarg);
        let (Some(name), Some(body)) = (block.and_then(Node::name), node.body()) else {
            return;
        };
        let is_block = |it: Node<'_>| it.kind() == Kind::Lvar && it.name() == Some(name);
        let is_call = |it: &Node<'_>| {
            it.kind() == Kind::Send && it.is_method("call") && it.receiver().is_some_and(is_block)
        };
        let calls: Vec<Node<'_>> = body.each_node().filter(is_call).collect();
        let passes_block = |it: &Node<'_>| it.arguments().any(|it| it.kind() == Kind::BlockPass);
        let assigns = |it: Node<'_>| it.kind() == Kind::Lvasgn && it.name() == Some(name);
        let is_shadowed =
            body.kind() == Kind::Block && body.arguments().any(|it| it.source() == name);
        if calls.is_empty()
            || calls.iter().any(passes_block)
            || is_shadowed
            || body.each_node().any(assigns)
        {
            return;
        }
        for call in calls.into_iter().filter(|it| !it.has_block()) {
            let message = format!("Use `yield` instead of `{name}.call`.");
            cx.offense_with_fix(call, message, |fixer, _| {
                let arguments: Vec<&str> = call.arguments().map(Node::source).collect();
                let arguments = arguments.join(", ");
                let code = match call.loc_is(Part::End, ")") {
                    _ if !call.has_arguments() => "yield".to_owned(),
                    true => format!("yield({arguments})"),
                    false => format!("yield {arguments}"),
                };
                fixer.replace(call, code);
            });
        }
    }
}
