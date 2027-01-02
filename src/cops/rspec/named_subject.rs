//! Adapted from rubocop-rspec's `rspec/named_subject.rb` (MIT, Copyright (c) 2014 Ian MacLeod).

use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::rspec::{Language, is_on_rspec};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

const MSG: &str = "Name your test subject if you need to reference it explicitly.";

pub(crate) fn def() -> CopDef {
    CopDef::new("RSpec/NamedSubject", |config| {
        let styles = [("always", Style::Always), ("named_only", Style::NamedOnly)];
        Ok(NamedSubject {
            language: Language::new(config)?,
            style: EnforcedStyle::new(config, &styles)?.chosen(),
            ignores_shared: config.is_on("IgnoreSharedExamples"),
        })
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Style {
    Always,
    NamedOnly,
}

struct NamedSubject {
    language: Language,
    style: Style,
    ignores_shared: bool,
}

impl Cop for NamedSubject {
    /// The Ruby starts from the examples and searches them.
    fn interests(&self) -> Interests {
        Interests::new().sends(&["subject"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if node.receiver().is_some() || node.has_arguments() || !self.is_checked(node) {
            return;
        }
        let allowed = self.style == Style::NamedOnly && !self.is_named(node);
        if let Some(selector) = node.selector().filter(|_| !allowed) {
            cx.offense(selector, MSG);
        }
    }
}

impl NamedSubject {
    /// Whether an example or a hook has it that no shared example is around.
    fn is_checked(&self, node: Node<'_>) -> bool {
        let mut found = false;
        for block in node.ancestors().filter(|node| node.kind() == Kind::Block) {
            if self.ignores_shared && self.is_shared_example(block) {
                found = false;
            }
            found = found || self.language.is_example(block) || self.language.is_hook(block);
        }
        found
    }

    fn is_shared_example(&self, block: Node<'_>) -> bool {
        let call = block.send_node().filter(|call| is_on_rspec(*call));
        let name = call.and_then(Node::method_name);
        name.is_some_and(|name| self.language.shared_groups.has_of(&["Examples"], name))
    }

    /// `subject_definition_is_named?`
    fn is_named(&self, node: Node<'_>) -> bool {
        let blocks = node.ancestors().filter(|node| node.kind() == Kind::Block);
        let mut bodies = blocks.filter_map(Node::body);
        let subject = bodies.find_map(|body| {
            let mut children = body.children();
            children.find(|child| self.language.is_subject(*child))
        });
        let call = subject.and_then(Node::send_node);
        call.is_some_and(Node::has_arguments)
    }
}
