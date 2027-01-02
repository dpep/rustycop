//! Adapted from rubocop-rspec's `rspec/subject_stub.rb` (MIT, Copyright (c) 2014 Ian MacLeod).

use crate::cops::support::rspec::{Defined, Language, RUNNERS, called, only_symbol};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

const MSG: &str = "Do not stub methods of the object under test.";

const MATCHERS: [&str; 4] = [
    "receive",
    "receive_messages",
    "receive_message_chain",
    "have_received",
];

pub(crate) fn def() -> CopDef {
    CopDef::new("RSpec/SubjectStub", |config| {
        Ok(SubjectStub {
            language: Language::new(config)?,
        })
    })
}

struct SubjectStub {
    language: Language,
}

impl Cop for SubjectStub {
    fn interests(&self) -> Interests {
        Interests::new().sends(&MATCHERS)
    }

    /// The Ruby starts from the groups. Most files have no such expectation.
    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let mut around = node.ancestors();
        if *cx.state::<bool>() || !around.any(|node| expected(node).is_some()) {
            return;
        }
        *cx.state() = true;
        for group in self.language.top_level_groups(cx) {
            let subjects = self
                .language
                .defined(group, |call| self.language.subject_name(call));
            let overrides = self.language.defined(group, |call| match called(call) {
                Some("let") => only_symbol(call),
                _ => None,
            });
            check(group, &[], &subjects, &overrides, cx);
        }
    }
}

/// `find_subject_expectations`, which enters these kinds of node alone.
fn check<'a>(
    node: Node<'a>,
    names: &[&'a str],
    subjects: &Defined<'a>,
    overrides: &Defined<'a>,
    cx: &mut Cx<'a>,
) {
    let [new, hidden] = [subjects, overrides].map(|defined| defined.get(&node.id()));
    let own: Vec<&str>;
    let names = match (new, hidden) {
        (None, None) => names,
        _ => {
            let all = names.iter().chain(new.into_iter().flatten()).copied();
            own = all
                .filter(|name| !hidden.is_some_and(|hidden| hidden.contains(name)))
                .collect();
            &own
        }
    };
    if expected(node).is_some_and(|name| name == "subject" || names.contains(&name)) {
        cx.offense(node, MSG);
        return;
    }
    for child in node.children() {
        if child.is_any(&[Kind::Send, Kind::Def, Kind::Block, Kind::Begin]) {
            check(child, names, subjects, overrides, cx);
        }
    }
}

/// `message_expectation?`: `expect(subject).to receive(:a)` and the like, and what it is about.
fn expected<'a>(node: Node<'a>) -> Option<&'a str> {
    if node.kind() != Kind::Send
        || !node
            .method_name()
            .is_some_and(|name| RUNNERS.contains(&name))
    {
        return None;
    }
    let target = node.receiver()?;
    let mut arguments = target.arguments();
    let name = match called(target)? {
        "expect" | "allow" => {
            let argument = arguments.next().filter(|it| !it.has_arguments())?;
            called(argument)?
        }
        "is_expected" => "subject",
        _ => return None,
    };
    let is_matcher = |node| called(node).is_some_and(|name| MATCHERS.contains(&name));
    let mut matchers = node.arguments();
    let is_one = arguments.next().is_none()
        && matchers.next()?.each_node().any(is_matcher)
        && matchers.next().is_none();
    is_one.then_some(name)
}
