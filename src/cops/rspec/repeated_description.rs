//! Adapted from rubocop-rspec's `rspec/repeated_description.rb` (MIT, Copyright (c) 2014 Ian MacLeod).

use crate::cops::support::duplication::{groups_of_same_code, groups_with_same};
use crate::cops::support::rspec::{Language, is_on_rspec};
use crate::plugin::{Cop, CopDef, Cx, Interests, Node};

const MSG: &str = "Don't repeat descriptions within an example group.";

pub(crate) fn def() -> CopDef {
    CopDef::new("RSpec/RepeatedDescription", |config| {
        Ok(RepeatedDescription {
            language: Language::new(config)?,
        })
    })
}

struct RepeatedDescription {
    language: Language,
}

impl Cop for RepeatedDescription {
    fn interests(&self) -> Interests {
        let groups: Vec<&str> = self.language.example_groups.iter().collect();
        Interests::new().plain_blocks_of(&groups)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if !node.send_node().is_some_and(is_on_rspec) {
            return;
        }
        let examples = self
            .language
            .in_scope(node, &self.language.examples)
            .into_iter();
        let (its, others): (Vec<_>, Vec<_>) = examples.partition(|example| is_its(*example));
        let calls = others.into_iter().filter_map(Node::send_node);
        // One without a description has none to repeat.
        let described = calls.filter(|call| call.has_arguments());
        for call in groups_with_same(described, |call| ((), call.arguments()))
            .into_iter()
            .flatten()
        {
            cx.offense(call, MSG);
        }
        // Their description is the code that they test.
        for example in groups_of_same_code(its.into_iter()).into_iter().flatten() {
            cx.offense(example, MSG);
        }
    }
}

fn is_its(example: Node<'_>) -> bool {
    example
        .send_node()
        .is_some_and(|call| call.is_method("its"))
}
