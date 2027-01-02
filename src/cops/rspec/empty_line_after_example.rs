//! Adapted from rubocop-rspec's `rspec/empty_line_after_example.rb` (MIT, Copyright (c) 2014 Ian MacLeod).

use crate::cops::support::empty_line_separation::{
    is_in_row_of_one_liners, missing_separating_line_offense,
};
use crate::cops::support::rspec::Language;
use crate::plugin::{Cop, CopDef, Cx, Interests, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("RSpec/EmptyLineAfterExample", |config| {
        Ok(EmptyLineAfterExample {
            language: Language::new(config)?,
            allows_rows: config.is_on("AllowConsecutiveOneLiners"),
        })
    })
}

struct EmptyLineAfterExample {
    language: Language,
    allows_rows: bool,
}

impl Cop for EmptyLineAfterExample {
    fn interests(&self) -> Interests {
        let examples: Vec<&str> = self.language.examples.iter().collect();
        Interests::new().plain_blocks_of(&examples)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let is_example = |node| self.language.is_example(node);
        if is_example(node) && !(self.allows_rows && is_in_row_of_one_liners(node, is_example)) {
            missing_separating_line_offense(node, cx, |method| {
                format!("Add an empty line after `{method}`.")
            });
        }
    }
}
