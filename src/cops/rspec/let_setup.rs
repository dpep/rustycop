//! Adapted from rubocop-rspec's `rspec/let_setup.rb` (MIT, Copyright (c) 2014 Ian MacLeod).

use crate::cops::support::rspec::{Language, called};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

const MSG: &str = "Do not use `let!` to setup objects not referenced in tests.";

pub(crate) fn def() -> CopDef {
    CopDef::new("RSpec/LetSetup", |config| {
        Ok(LetSetup {
            language: Language::new(config)?,
        })
    })
}

struct LetSetup {
    language: Language,
}

impl Cop for LetSetup {
    /// The Ruby starts from the groups. Few have one of these.
    fn interests(&self) -> Interests {
        Interests::new().sends(&["let!"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let passed = node
            .last_argument()
            .filter(|it| it.kind() == Kind::BlockPass);
        let helper = passed.map(|_| node).or(node.block_node());
        let Some(helper) = helper.filter(|helper| self.language.is_let(*helper)) else {
            return;
        };
        let Some(name) = let_bang(helper) else {
            return;
        };
        let mut around = helper.ancestors();
        let Some(group) = around.find(|it| self.ends_scope(*it)) else {
            return;
        };
        if !self.language.changes_scope(group) {
            return;
        }
        let mut outer = group
            .ancestors()
            .filter(|it| self.language.changes_scope(*it));
        let overrides = |outer: Node<'a>| {
            let mut lets = self.language.lets(outer).into_iter();
            lets.any(|it| let_bang(it).is_some_and(|other| name.same_code(other)))
        };
        if outer.any(overrides) {
            return;
        }
        let Some(method) = name.str_value().or(name.name()) else {
            return cx.hand_over("a name that isn't valid UTF-8");
        };
        let is_call = |it: Node<'_>| called(it) == Some(method) && !it.has_arguments();
        if !group.each_node().any(is_call) {
            cx.offense(node, MSG);
        }
    }
}

impl LetSetup {
    fn ends_scope(&self, node: Node<'_>) -> bool {
        let language = &self.language;
        language.changes_scope(node) || language.is_example(node) || language.is_let(node)
    }
}

/// The name that a `let!` defines, if it is a symbol or a string.
fn let_bang(helper: Node<'_>) -> Option<Node<'_>> {
    let call = match helper.kind() {
        Kind::Send => helper,
        _ => helper.send_node()?,
    };
    let name = call
        .first_argument()
        .filter(|_| called(call) == Some("let!"))?;
    let count = if call.is(helper) { 2 } else { 1 };
    let is_one = call.arguments().count() == count && name.is_any(&[Kind::Sym, Kind::Str]);
    is_one.then_some(name)
}
