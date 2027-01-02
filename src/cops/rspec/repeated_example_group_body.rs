//! Adapted from rubocop-rspec's `rspec/repeated_example_group_body.rb` (MIT, Copyright (c) 2014 Ian MacLeod).

use crate::cops::support::duplication::groups_with_same;
use crate::cops::support::repeated_items::{example_groups_in_row, report};
use crate::cops::support::rspec::Language;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("RSpec/RepeatedExampleGroupBody", |config| {
        Ok(RepeatedExampleGroupBody {
            language: Language::new(config)?,
        })
    })
}

struct RepeatedExampleGroupBody {
    language: Language,
}

impl Cop for RepeatedExampleGroupBody {
    /// The Ruby starts from the sequence that they are in.
    fn interests(&self) -> Interests {
        let groups: Vec<&str> = self.language.example_groups.iter().collect();
        Interests::new().plain_blocks_of(&groups)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let groups = example_groups_in_row(node, |it| {
            it.kind() == Kind::Block && it.body().is_some() && self.language.is_example_group(it)
        });
        // The description doesn't count, unless it is a constant.
        let parts = |group: Node<'a>| {
            let mut metadata = group.send_node().into_iter().flat_map(Node::arguments);
            let description = metadata.next();
            let constant = description.filter(|it| it.kind() == Kind::Const);
            let key = (description.is_some(), constant.is_some());
            (
                key,
                constant.into_iter().chain(metadata).chain(group.body()),
            )
        };
        report(groups_with_same(groups.into_iter(), parts), "body", cx);
    }
}
