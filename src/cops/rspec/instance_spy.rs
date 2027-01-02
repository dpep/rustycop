//! Adapted from rubocop-rspec's `rspec/instance_spy.rb` (MIT, Copyright (c) 2014 Ian MacLeod).

use crate::cops::support::rspec::{Language, called};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span};

const MSG: &str = "Use `instance_spy` when you check your double with `have_received`.";

pub(crate) fn def() -> CopDef {
    CopDef::new("RSpec/InstanceSpy", |config| {
        Ok(InstanceSpy {
            language: Language::new(config)?,
        })
    })
}

struct InstanceSpy {
    language: Language,
}

impl Cop for InstanceSpy {
    /// The Ruby starts from the examples and searches them.
    fn interests(&self) -> Interests {
        Interests::new().sends(&["as_null_object"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(double) = node.receiver().filter(|_| !node.has_arguments()) else {
            return;
        };
        let variable = node.parent().filter(|it| it.kind() == Kind::Lvasgn);
        let Some(variable) = variable.and_then(Node::name) else {
            return;
        };
        if called(double) != Some("instance_double") {
            return;
        }
        let mut examples = node.ancestors().filter(|it| self.language.is_example(*it));
        if !examples.any(|example| example.each_node().any(|it| expects_call(it, variable))) {
            return;
        }
        cx.offense_with_fix(double, MSG, |fixer, _| {
            if let Some(selector) = double.selector() {
                fixer.replace(selector, "instance_spy");
            }
            if let (Some(dot), Some(selector)) = (node.loc(Part::Dot), node.selector()) {
                fixer.remove(Span::new(dot.start, selector.end));
            }
        });
    }
}

/// `expect(variable).to have_received(...)`
fn expects_call(node: Node<'_>, variable: &str) -> bool {
    let is_variable = |it: Node<'_>| it.kind() == Kind::Lvar && it.name() == Some(variable);
    let is_about_it = |target: Node<'_>| {
        let mut arguments = target.arguments();
        called(target) == Some("expect")
            && arguments.next().is_some_and(is_variable)
            && arguments.next().is_none()
    };
    node.kind() == Kind::Send
        && node.is_method("to")
        && node.receiver().is_some_and(is_about_it)
        && node.first_argument().and_then(called) == Some("have_received")
}
