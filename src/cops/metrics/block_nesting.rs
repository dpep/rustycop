//! Adapted from RuboCop's `metrics/block_nesting.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::ignored_node::{ignore_node, is_part_of_ignored_node};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, NodeId, Value};

pub(crate) fn def() -> CopDef {
    CopDef::new("Metrics/BlockNesting", |config| {
        Ok(BlockNesting {
            max: config.limit("Max")?,
            written_max: config.get("Max").map(Value::to_string).unwrap_or_default(),
            counts_blocks: config.is_on("CountBlocks"),
            counts_modifiers: config.is_on("CountModifierForms"),
        })
    })
}

struct BlockNesting {
    max: i64,
    /// With its fraction.
    written_max: String,
    counts_blocks: bool,
    counts_modifiers: bool,
}

/// What is around the current node and counts.
#[derive(Default)]
struct Around(Vec<NodeId>);

impl Cop for BlockNesting {
    fn interests(&self) -> Interests {
        use Kind::*;
        let interests = Interests::new().kinds(&[
            Case, CaseMatch, If, While, WhilePost, Until, UntilPost, For, Resbody,
        ]);
        if self.counts_blocks {
            interests.kinds(Kind::ANY_BLOCK)
        } else {
            interests
        }
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        while let Some(&outer) = cx.state::<Around>().0.last()
            && !cx.node(outer).contains(node)
        {
            cx.state::<Around>().0.pop();
        }
        let counts = node.kind() != Kind::If
            || (!node.is_elsif() && (self.counts_modifiers || !node.is_modifier_form()));
        let around = &mut cx.state::<Around>().0;
        if counts {
            around.push(node.id());
        }
        let level = around.len() as i64;
        if level <= self.max {
            return;
        }
        cx.exclude_limit("Max", level);
        if !is_part_of_ignored_node(cx, node) {
            let max = &self.written_max;
            let message = format!("Avoid more than {max} levels of block nesting.");
            cx.offense_with_fix(node, message, |_, cx| ignore_node(cx, node));
        }
    }
}
