//! Adapted from rubocop-rspec's `rspec/repeated_example_group_description.rb` (MIT, Copyright (c) 2014 Ian MacLeod).

use crate::cops::support::duplication::groups_with_same;
use crate::cops::support::repeated_items::{example_groups_in_row, report};
use crate::cops::support::rspec::Language;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("RSpec/RepeatedExampleGroupDescription", |config| {
        Ok(RepeatedExampleGroupDescription {
            language: Language::new(config)?,
        })
    })
}

struct RepeatedExampleGroupDescription {
    language: Language,
}

impl Cop for RepeatedExampleGroupDescription {
    /// The Ruby starts from the sequence that they are in.
    fn interests(&self) -> Interests {
        let groups: Vec<&str> = self.language.example_groups.iter().collect();
        Interests::new().blocks_of(&groups)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let groups = example_groups_in_row(node, |it| self.language.is_example_group(it));
        // With numbered parameters, all count as the same.
        let parts = |group: Node<'a>| {
            let call = group.send_node().filter(|_| group.kind() == Kind::Block);
            (call.is_some(), call.into_iter().flat_map(Node::arguments))
        };
        let is_empty = |group: &Node<'a>| {
            let (is_plain, mut description) = parts(*group);
            is_plain && description.next().is_none()
        };
        let groups = groups.into_iter().filter(|group| !is_empty(group));
        report(groups_with_same(groups, parts), "description", cx);
    }
}
