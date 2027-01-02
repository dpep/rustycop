//! Adapted from rubocop-rspec's `rspec/subject_stub.rb` (MIT, Copyright (c) 2014 Ian MacLeod).

use crate::cops::support::rspec::{Language, called};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, NodeId};
use std::collections::HashMap;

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

/// The names that example groups define themselves.
type Defined<'a> = HashMap<NodeId, Vec<&'a str>>;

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
            let subjects = self.defined(group, |call| self.subject(call));
            let overrides = self.defined(group, |call| match called(call) {
                Some("let") => only_symbol(call),
                _ => None,
            });
            check(group, &[], &subjects, &overrides, cx);
        }
    }
}

impl SubjectStub {
    /// The name of the subject that a call with a block defines.
    fn subject<'a>(&self, call: Node<'a>) -> Option<&'a str> {
        let name = called(call).filter(|name| self.language.subjects.has(name))?;
        match call.has_arguments() {
            true => only_symbol(call),
            false => Some(name),
        }
    }

    fn defined<'a>(
        &self,
        top: Node<'a>,
        name_in: impl Fn(Node<'a>) -> Option<&'a str>,
    ) -> Defined<'a> {
        let mut defined = Defined::new();
        for block in top.descendants().filter(|node| node.kind() == Kind::Block) {
            let Some(name) = block.send_node().and_then(&name_in) else {
                continue;
            };
            let blocks = block.ancestors().filter(|node| node.kind() == Kind::Block);
            let mut groups = blocks.filter(|node| self.language.is_example_group(*node));
            if let Some(group) = groups.next() {
                defined.entry(group.id()).or_default().push(name);
            }
        }
        defined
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

/// The argument, if it is one symbol.
fn only_symbol<'a>(call: Node<'a>) -> Option<&'a str> {
    let mut arguments = call.arguments();
    let symbol = arguments.next().filter(|it| it.kind() == Kind::Sym)?;
    symbol.name().filter(|_| arguments.next().is_none())
}

/// `message_expectation?`: `expect(subject).to receive(:a)` and the like, and what it is about.
fn expected<'a>(node: Node<'a>) -> Option<&'a str> {
    if node.kind() != Kind::Send || !matches!(node.method_name(), Some("to" | "to_not" | "not_to"))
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
