//! Adapted from rubocop-rspec's `rspec/pending_without_reason.rb` (MIT, Copyright (c) 2014 Ian MacLeod).

use crate::cops::support::rspec::{Language, called, is_on_rspec};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("RSpec/PendingWithoutReason", |config| {
        Ok(PendingWithoutReason {
            language: Language::new(config)?,
        })
    })
}

struct PendingWithoutReason {
    language: Language,
}

impl Cop for PendingWithoutReason {
    fn interests(&self) -> Interests {
        let names = self.language.example_groups.iter();
        let names: Vec<&str> = names.chain(self.language.examples.iter()).collect();
        Interests::new().sends(&names)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if !is_on_rspec(node) {
            return;
        }
        if let Some(pending) = metadata(node) {
            report(node, pending, cx);
        }
        let Some(name) = node.method_name() else {
            return;
        };
        let skips_group = self.language.example_groups.has_of(&["Skipped"], name);
        if !skips_group && !self.is_pending(name) {
            return;
        }
        let Some(parent) = parent(node) else {
            return;
        };
        let bare = called(node).filter(|name| !node.has_arguments() && self.is_pending(name));
        if self.language.is_spec_group(parent) || self.is_rspecs_group(node) {
            if let Some(pending) = bare {
                report(node, pending, cx);
            }
            let block = node.parent().filter(|parent| parent.kind().is_any_block());
            let with_block = block.and_then(Node::send_node).and_then(called);
            if let Some(pending) = with_block.filter(|name| self.is_pending(name)) {
                report(node, pending, cx);
            }
            if skips_group {
                report(node, "skip", cx);
            }
        } else if let Some(pending) = bare.filter(|_| self.language.is_example(parent)) {
            report(node, pending, cx);
        }
    }
}

impl PendingWithoutReason {
    fn is_pending(&self, name: &str) -> bool {
        self.language.examples.has_of(&["Skipped", "Pending"], name)
    }

    /// `block_node_example_group?`
    fn is_rspecs_group(&self, node: Node<'_>) -> bool {
        let block = node.block_node().filter(|_| node.receiver().is_some());
        block.is_some_and(|block| self.language.is_example_group(block))
    }
}

fn report<'a>(node: Node<'a>, pending: &str, cx: &mut Cx<'a>) {
    cx.offense(node, format!("Give the reason for {pending}."));
}

/// `:skip` or `skip: true` at the end, and the same with `pending`.
fn metadata<'a>(call: Node<'a>) -> Option<&'a str> {
    let pending = |node: Node<'a>| {
        let name = node.name().filter(|_| node.kind() == Kind::Sym);
        name.filter(|name| matches!(*name, "pending" | "skip"))
    };
    let last = call.last_argument()?;
    if last.kind() != Kind::Hash {
        return pending(last);
    }
    let mut pairs = last.pairs().filter(|pair| {
        let value = pair.pair_value();
        value.is_some_and(|value| value.kind() == Kind::True)
    });
    pairs.find_map(|pair| pair.key().and_then(pending))
}

/// What the call, or its block, is in, past a sequence.
fn parent(node: Node<'_>) -> Option<Node<'_>> {
    let parent = node.block_node().unwrap_or(node).parent()?;
    match parent.kind() {
        Kind::Begin => Some(parent.parent().unwrap_or(parent)),
        _ => Some(parent),
    }
}
