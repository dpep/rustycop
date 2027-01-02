//! Adapted from rubocop-rspec's `rspec/overwriting_setup.rb` (MIT, Copyright (c) 2014 Ian MacLeod).

use crate::cops::support::rspec::{Language, called, is_on_rspec};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("RSpec/OverwritingSetup", |config| {
        Ok(OverwritingSetup {
            language: Language::new(config)?,
        })
    })
}

struct OverwritingSetup {
    language: Language,
}

impl Cop for OverwritingSetup {
    fn interests(&self) -> Interests {
        let groups: Vec<&str> = self.language.example_groups.iter().collect();
        Interests::new().plain_blocks_of(&groups)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if !node.send_node().is_some_and(is_on_rspec) {
            return;
        }
        let mut names: Vec<&str> = Vec::new();
        for child in node.body().into_iter().flat_map(Node::children) {
            let Some(call) = self.setup(child) else {
                continue;
            };
            let mut arguments = call.arguments();
            let name = match (arguments.next(), arguments.next()) {
                (None, _) => Some("subject"),
                (Some(name), None) => match name.kind() {
                    Kind::Str => name.str_value(),
                    Kind::Sym => name.name(),
                    _ => None,
                },
                _ => None,
            };
            let Some(name) = name else {
                return cx.hand_over("RuboCop fails on a name that isn't a symbol or a string");
            };
            if names.contains(&name) {
                cx.offense(child, format!("`{name}` is already defined."));
            } else {
                names.push(name);
            }
        }
    }
}

impl OverwritingSetup {
    /// `common_setup?`, and the call that defines it.
    fn setup<'a>(&self, node: Node<'a>) -> Option<Node<'a>> {
        let call = node.send_node().filter(|_| node.kind() == Kind::Block)?;
        let name = called(call)?;
        let is_setup = (self.language.helpers.has(name) || self.language.subjects.has(name))
            && call.arguments().all(|it| it.kind().is_basic_literal());
        is_setup.then_some(call)
    }
}
