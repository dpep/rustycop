//! Adapted from rubocop-rspec's `rspec/empty_line_after_final_let.rb` (MIT, Copyright (c) 2014 Ian MacLeod).

use crate::cops::support::empty_line_separation::missing_separating_line_offense;
use crate::cops::support::rspec::{Language, is_on_rspec};
use crate::plugin::{Cop, CopDef, Cx, Interests, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("RSpec/EmptyLineAfterFinalLet", |config| {
        Ok(EmptyLineAfterFinalLet {
            language: Language::new(config)?,
        })
    })
}

struct EmptyLineAfterFinalLet {
    language: Language,
}

impl Cop for EmptyLineAfterFinalLet {
    fn interests(&self) -> Interests {
        let language = &self.language;
        let groups = language.example_groups.iter();
        let groups = groups.chain(language.shared_groups.iter());
        let names: Vec<&str> = groups.chain(language.includes.iter()).collect();
        Interests::new().plain_blocks_of(&names)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(body) = node
            .body()
            .filter(|_| node.send_node().is_some_and(is_on_rspec))
        else {
            return;
        };
        let lets = body.children().filter(|child| self.language.is_let(*child));
        if let Some(last) = lets.last() {
            missing_separating_line_offense(last, cx, |method| {
                format!("Add an empty line after the last `{method}`.")
            });
        }
    }
}
