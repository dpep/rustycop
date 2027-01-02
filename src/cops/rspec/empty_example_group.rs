//! Adapted from rubocop-rspec's `rspec/empty_example_group.rb` (MIT, Copyright (c) 2014 Ian MacLeod).

use crate::cops::support::range_help::by_whole_lines_with_newline;
use crate::cops::support::rspec::{Language, called, is_on_rspec};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

const MSG: &str = "Empty example group detected.";

pub(crate) fn def() -> CopDef {
    CopDef::new("RSpec/EmptyExampleGroup", |config| {
        Ok(EmptyExampleGroup {
            language: Language::new(config)?,
        })
    })
}

struct EmptyExampleGroup {
    language: Language,
}

impl Cop for EmptyExampleGroup {
    fn interests(&self) -> Interests {
        let groups: Vec<&str> = self.language.example_groups.iter().collect();
        Interests::new().plain_blocks_of(&groups)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(call) = node.send_node().filter(|call| is_on_rspec(*call)) else {
            return;
        };
        if node.body().is_some_and(|body| !self.is_offensive(body)) {
            return;
        }
        let is_allowed =
            |node: Node<'a>| node.kind().is_any_def() || self.language.is_example(node);
        if node.ancestors().any(is_allowed) {
            return;
        }
        cx.offense_with_fix(call, MSG, |fixer, cx| {
            fixer.remove(by_whole_lines_with_newline(cx, node));
        });
    }
}

impl EmptyExampleGroup {
    fn is_offensive(&self, body: Node<'_>) -> bool {
        !self.has_examples(body) && !self.conditionals_have_examples(body)
    }

    fn conditionals_have_examples(&self, body: Node<'_>) -> bool {
        body.is_any(&[Kind::Begin, Kind::Case])
            && body
                .descendants()
                .any(|node| self.branches_have_examples(node))
    }

    /// `examples_in_branches?`
    fn branches_have_examples(&self, node: Node<'_>) -> bool {
        let has_examples = |branch: Node<'_>| self.has_examples(branch);
        node.is_any(&[Kind::If, Kind::Case])
            && node.branches().into_iter().flatten().any(has_examples)
    }

    /// `examples?`
    fn has_examples(&self, node: Node<'_>) -> bool {
        let is_one = |node| self.is_or_holds_examples(node) || self.branches_have_examples(node);
        is_one(node) || node.kind() == Kind::Begin && node.children().any(is_one)
    }

    /// `examples_directly_or_in_block?`
    fn is_or_holds_examples(&self, node: Node<'_>) -> bool {
        let Language {
            examples,
            example_groups,
            includes,
            hooks,
            ..
        } = &self.language;
        let is_example = |name: &str| examples.has(name) || includes.has(name);
        if node.kind() != Kind::Block {
            return called(node).is_some_and(is_example);
        }
        let Some(call) = node.send_node() else {
            return false;
        };
        let name = call.method_name().filter(|_| is_on_rspec(call));
        if name.is_some_and(|name| is_example(name) || example_groups.has(name)) {
            return true;
        }
        let is_hook = called(call).is_some_and(|name| hooks.has(name));
        !is_hook && node.body().is_some_and(|body| self.has_examples(body))
    }
}
