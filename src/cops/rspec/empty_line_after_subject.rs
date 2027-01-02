//! Adapted from rubocop-rspec's `rspec/empty_line_after_subject.rb` (MIT, Copyright (c) 2014 Ian MacLeod).

use crate::cops::support::empty_line_separation::missing_separating_line_offense;
use crate::cops::support::rspec::Language;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("RSpec/EmptyLineAfterSubject", |config| {
        Ok(EmptyLineAfterSubject {
            language: Language::new(config)?,
        })
    })
}

struct EmptyLineAfterSubject {
    language: Language,
}

impl Cop for EmptyLineAfterSubject {
    fn interests(&self) -> Interests {
        let subjects: Vec<&str> = self.language.subjects.iter().collect();
        Interests::new().plain_blocks_of(&subjects)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if self.language.is_subject(node) && self.is_inside_example_group(node) {
            missing_separating_line_offense(node, cx, |method| {
                format!("Add an empty line after `{method}`.")
            });
        }
    }
}

impl EmptyLineAfterSubject {
    /// Whether the file's statement around it is a group.
    fn is_inside_example_group(&self, node: Node<'_>) -> bool {
        let is_top = |parent: Node<'_>| parent.kind() == Kind::Begin && parent.parent().is_none();
        let mut around = std::iter::once(node).chain(node.ancestors());
        let statement = around.find(|node| node.parent().is_none_or(is_top));
        statement.is_some_and(|it| self.language.is_spec_group(it))
    }
}
