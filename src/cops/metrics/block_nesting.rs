//! Adapted from RuboCop's `metrics/block_nesting.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::ignored_node::{ignore_node, is_part_of_ignored_node};
use crate::plugin::{ConfigError, Cop, CopDef, Cx, Interests, Kind, Node, NodeId, Value};

pub(crate) fn def() -> CopDef {
    CopDef::new("Metrics/BlockNesting", |config| {
        let is_on = |option| config.get(option).is_some_and(Value::is_truthy);
        let max = config.get("Max").and_then(Value::as_int);
        Ok(BlockNesting {
            max: max.ok_or_else(|| ConfigError("Max is not a number".into()))?,
            counts_blocks: is_on("CountBlocks"),
            counts_modifiers: is_on("CountModifierForms"),
        })
    })
}

struct BlockNesting {
    max: i64,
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
            let message = format!("Avoid more than {} levels of block nesting.", self.max);
            cx.offense_with_fix(node, message, |_, cx| ignore_node(cx, node));
        }
    }
}
