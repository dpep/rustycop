//! Adapted from rubocop-rspec's `rspec/repeated_example.rb` (MIT, Copyright (c) 2014 Ian MacLeod).

use crate::cops::support::duplication::groups_with_same;
use crate::cops::support::rspec::{Language, is_on_rspec};
use crate::plugin::{Cop, CopDef, Cx, Interests, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("RSpec/RepeatedExample", |config| {
        Ok(RepeatedExample {
            language: Language::new(config)?,
        })
    })
}

struct RepeatedExample {
    language: Language,
}

impl Cop for RepeatedExample {
    fn interests(&self) -> Interests {
        let groups: Vec<&str> = self.language.example_groups.iter().collect();
        Interests::new().plain_blocks_of(&groups)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if !node.send_node().is_some_and(is_on_rspec) {
            return;
        }
        let examples = self.language.in_scope(node, &self.language.examples);
        // The description counts for `its` alone, as that is code.
        let parts = |example: Node<'a>| {
            let call = example.send_node();
            let is_its = call.is_some_and(|call| call.is_method("its"));
            let has_arguments = call.is_some_and(Node::has_arguments);
            let arguments = call.into_iter().flat_map(Node::arguments);
            let counted = arguments.skip(usize::from(!is_its));
            let key = (is_its, has_arguments, example.body().is_some());
            (key, example.body().into_iter().chain(counted))
        };
        for repeated in groups_with_same(examples.into_iter(), parts) {
            for example in &repeated {
                let others = repeated.iter().filter(|other| !other.is(*example));
                let mut lines: Vec<u32> = others.map(|other| other.first_line()).collect();
                lines.sort_unstable();
                lines.dedup();
                let lines: Vec<String> = lines.iter().map(u32::to_string).collect();
                let message = format!(
                    "Don't repeat examples within an example group. Repeated on line(s) {}.",
                    lines.join(", ")
                );
                cx.offense(*example, message);
            }
        }
    }
}
