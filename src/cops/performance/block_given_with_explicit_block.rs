//! Adapted from rubocop-performance's `performance/block_given_with_explicit_block.rb` (MIT, Copyright (c) 2012-26 Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, NodeId};

const MESSAGE: &str = "Check block argument explicitly instead of using `block_given?`.";

pub(crate) fn def() -> CopDef {
    CopDef::new("Performance/BlockGivenWithExplicitBlock", |_| {
        Ok(BlockGivenWithExplicitBlock)
    })
}

struct BlockGivenWithExplicitBlock;

/// The last method that was looked at, and whether it assigns its block argument.
#[derive(Default)]
struct Last(Option<(NodeId, bool)>);

impl Cop for BlockGivenWithExplicitBlock {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["block_given?"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(method) = node.ancestors().find(|it| it.kind().is_any_def()) else {
            return;
        };
        let mut parameters = method.arguments();
        let block = parameters.find(|it| it.kind() == Kind::Blockarg);
        let Some(name) = block.and_then(Node::name) else {
            return;
        };
        let last = cx.state::<Last>().0.filter(|&(id, _)| id == method.id());
        let is_assigned = last.map(|(_, answer)| answer).unwrap_or_else(|| {
            let assigns = |it: Node<'_>| it.kind() == Kind::Lvasgn && it.name() == Some(name);
            method.descendants().any(assigns)
        });
        cx.state::<Last>().0 = Some((method.id(), is_assigned));
        if !is_assigned {
            cx.offense_with_fix(node, MESSAGE, |fixer, _| fixer.replace(node, name));
        }
    }
}
