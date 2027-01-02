//! Adapted from rubocop-rspec's `rspec/void_expect.rb` (MIT, Copyright (c) 2014 Ian MacLeod).

use crate::cops::support::rspec::{Language, called};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

const MSG: &str =
    "Do not use `expect()` without `.to` or `.not_to`. Chain the methods or remove it.";

pub(crate) fn def() -> CopDef {
    CopDef::new("RSpec/VoidExpect", |config| {
        Ok(VoidExpect {
            language: Language::new(config)?,
        })
    })
}

struct VoidExpect {
    language: Language,
}

impl Cop for VoidExpect {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["expect"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if called(node).is_none() {
            return;
        }
        let takes_nothing = |block: &Node<'_>| {
            let arguments = block.args().filter(|_| block.kind() == Kind::Block);
            arguments.is_some_and(|arguments| arguments.first_child().is_none())
        };
        let block = node.block_node().filter(takes_nothing);
        // RuboCop shows one offense of those that start at the same place, the first.
        for expect in block.into_iter().chain([node]) {
            if is_void(expect) && self.language.is_in_example(expect) {
                cx.offense(expect, MSG);
            }
        }
    }
}

fn is_void(expect: Node<'_>) -> bool {
    expect.parent().is_some_and(|parent| match parent.kind() {
        Kind::Begin => true,
        // The Ruby compares code, so the `expect` of `expect { expect }` is one as well.
        Kind::Block => parent.body().is_some_and(|body| body.same_code(expect)),
        _ => false,
    })
}
