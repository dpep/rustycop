//! Adapted from rubocop-rspec's `rspec/empty_line_after_example_group.rb` (MIT, Copyright (c) 2014 Ian MacLeod).

use crate::cops::support::empty_line_separation::missing_separating_line_offense;
use crate::cops::support::rspec::{Language, is_on_rspec};
use crate::plugin::{Cop, CopDef, Cx, Interests, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("RSpec/EmptyLineAfterExampleGroup", |config| {
        Ok(EmptyLineAfterExampleGroup {
            language: Language::new(config)?,
        })
    })
}

struct EmptyLineAfterExampleGroup {
    language: Language,
}

impl Cop for EmptyLineAfterExampleGroup {
    fn interests(&self) -> Interests {
        let groups = self.language.example_groups.iter();
        let groups: Vec<&str> = groups.chain(self.language.shared_groups.iter()).collect();
        Interests::new().plain_blocks_of(&groups)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if node.send_node().is_some_and(is_on_rspec) {
            missing_separating_line_offense(node, cx, |method| {
                format!("Add an empty line after `{method}`.")
            });
        }
    }
}
