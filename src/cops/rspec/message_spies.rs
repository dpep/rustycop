//! Adapted from rubocop-rspec's `rspec/message_spies.rb` (MIT, Copyright (c) 2014 Ian MacLeod).

use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::rspec::{RUNNERS, called};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

const RECEIVE: &str = "Prefer `receive` for setting message expectations.";

pub(crate) fn def() -> CopDef {
    CopDef::new("RSpec/MessageSpies", |config| {
        let styles = [("have_received", true), ("receive", false)];
        Ok(MessageSpies {
            wants_spies: EnforcedStyle::new(config, &styles)?,
        })
    })
}

struct MessageSpies {
    wants_spies: EnforcedStyle<bool>,
}

impl Cop for MessageSpies {
    /// The Ruby starts from `to`, of which most are about something else.
    fn interests(&self) -> Interests {
        Interests::new().sends(&["receive", "have_received"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(name) = called(node) else {
            return;
        };
        let wants_spies = self.wants_spies.chosen();
        let is_preferred = |name: &str| (name == "have_received") == wants_spies;
        // None after the first one that is right counts.
        let counts = |expectation: Node<'a>| {
            let matchers = expectation.each_node().take_while(|it| !it.is(node));
            !matchers
                .filter_map(called)
                .any(|it| matches!(it, "receive" | "have_received") && is_preferred(it))
        };
        let around = node.ancestors().filter_map(|it| Some((it, expected(it)?)));
        // The outermost one reports it first.
        let Some((_, expected)) = around.filter(|(it, _)| counts(*it)).last() else {
            return;
        };
        if is_preferred(name) {
            return self.wants_spies.correct_style_detected(cx);
        }
        let Some(selector) = node.selector() else {
            return;
        };
        let message = match wants_spies {
            true => format!(
                "Prefer `have_received` for setting message expectations. Setup `{}` as a spy \
                 using `allow` or `instance_spy`.",
                expected.source()
            )
            .into(),
            false => std::borrow::Cow::Borrowed(RECEIVE),
        };
        cx.offense_with_fix(selector, message, |_, cx| {
            self.wants_spies.opposite_style_detected(cx);
        });
    }
}

/// `message_expectation`: what `expect(it).to ...` and the like are about.
fn expected<'a>(node: Node<'a>) -> Option<Node<'a>> {
    let is_one = node.kind() == Kind::Send
        && node
            .method_name()
            .is_some_and(|name| RUNNERS.contains(&name));
    let expect = node.receiver().filter(|_| is_one)?;
    let mut arguments = expect.arguments();
    let only = arguments.next().filter(|_| arguments.next().is_none());
    only.filter(|_| called(expect) == Some("expect"))
}
