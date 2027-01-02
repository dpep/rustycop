//! Adapted from rubocop-rspec's `rspec/empty_line_after_hook.rb` (MIT, Copyright (c) 2014 Ian MacLeod).

use crate::cops::support::empty_line_separation::{
    is_in_row_of_one_liners, missing_separating_line_offense,
};
use crate::cops::support::rspec::Language;
use crate::plugin::{Cop, CopDef, Cx, Interests, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("RSpec/EmptyLineAfterHook", |config| {
        Ok(EmptyLineAfterHook {
            language: Language::new(config)?,
            allows_rows: config.is_on("AllowConsecutiveOneLiners"),
        })
    })
}

struct EmptyLineAfterHook {
    language: Language,
    allows_rows: bool,
}

impl Cop for EmptyLineAfterHook {
    fn interests(&self) -> Interests {
        let hooks: Vec<&str> = self.language.hooks.iter().collect();
        Interests::new().blocks_of(&hooks)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let is_hook = |node| self.language.is_hook(node);
        if is_hook(node) && !(self.allows_rows && is_in_row_of_one_liners(node, is_hook)) {
            missing_separating_line_offense(node, cx, |method| {
                format!("Add an empty line after `{method}`.")
            });
        }
    }
}
