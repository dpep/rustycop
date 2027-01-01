//! Adapted from RuboCop's `metrics/block_length.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::allowed_methods::AllowedMethods;
use crate::cops::support::allowed_pattern::AllowedPatterns;
use crate::cops::support::code_length::CodeLength;
use crate::cops::support::util::is_space;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Metrics/BlockLength", |config| {
        Ok(BlockLength {
            length: CodeLength::new(config)?,
            methods: AllowedMethods::new(config),
            patterns: AllowedPatterns::new(config)?,
        })
    })
}

struct BlockLength {
    length: CodeLength,
    methods: AllowedMethods,
    patterns: AllowedPatterns,
}

impl Cop for BlockLength {
    fn interests(&self) -> Interests {
        Interests::new().kinds(Kind::ANY_BLOCK)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if self.length.may_exceed(node)
            && !node
                .method_name()
                .is_some_and(|name| self.allows(name, node))
            && !node.is_class_constructor()
        {
            self.length.check(node, node, "Block", cx);
        }
    }
}

impl BlockLength {
    fn allows(&self, name: &str, block: Node<'_>) -> bool {
        self.methods.allow(name)
            || self.patterns.allow(name)
            || self
                .methods
                .names()
                .any(|allowed| is_call_of(allowed, name, block))
    }
}

/// `Foo.bar` allows that call, where `bar` allows every one.
fn is_call_of(allowed: &str, name: &str, block: Node<'_>) -> bool {
    let mut parts = allowed.split('.');
    let (Some(on), Some(method)) = (parts.next(), parts.next()) else {
        return false;
    };
    method == name
        && block.receiver().is_some_and(|receiver| {
            let source = receiver.source().chars().filter(|&c| !is_space(c));
            source.eq(on.chars())
        })
}
