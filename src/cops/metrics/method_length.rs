//! Adapted from RuboCop's `metrics/method_length.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::allowed_methods::AllowedMethods;
use crate::cops::support::allowed_pattern::AllowedPatterns;
use crate::cops::support::code_length::CodeLength;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Literal, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Metrics/MethodLength", |config| {
        Ok(MethodLength {
            length: CodeLength::new(config)?,
            methods: AllowedMethods::new(config),
            patterns: AllowedPatterns::new(config)?,
        })
    })
}

struct MethodLength {
    length: CodeLength,
    methods: AllowedMethods,
    patterns: AllowedPatterns,
}

impl Cop for MethodLength {
    fn interests(&self) -> Interests {
        Interests::new()
            .kinds(Kind::ANY_DEF)
            .blocks_of(&["define_method"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if !self.length.may_exceed(node) {
            return;
        }
        let name = if node.kind().is_any_def() {
            node.method_name()
        } else {
            let argument = node.send_node().and_then(Node::first_argument);
            match argument.and_then(Node::value) {
                Some(Literal::Str(name)) => Some(name),
                _ => None,
            }
        };
        if name.is_some_and(|name| self.methods.allow(name) || self.patterns.allow(name)) {
            return;
        }
        self.length.check(node, node, "Method", cx);
    }
}
