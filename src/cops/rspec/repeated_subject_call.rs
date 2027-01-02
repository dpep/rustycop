//! Adapted from rubocop-rspec's `rspec/repeated_subject_call.rb` (MIT, Copyright (c) 2014 Ian MacLeod).

use crate::cops::support::rspec::{Defined, Language, called};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

const MSG: &str = "Calls to subject are memoized, this block is misleading";

pub(crate) fn def() -> CopDef {
    CopDef::new("RSpec/RepeatedSubjectCall", |config| {
        Ok(RepeatedSubjectCall {
            language: Language::new(config)?,
        })
    })
}

struct RepeatedSubjectCall {
    language: Language,
}

impl Cop for RepeatedSubjectCall {
    fn interests(&self) -> Interests {
        Interests::new().plain_blocks_of(&["expect"])
    }

    /// The Ruby starts from the groups. Few files have such a block.
    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if *cx.state::<bool>() || !self.repeats_call(node) {
            return;
        }
        *cx.state() = true;
        for group in self.language.top_level_groups(cx) {
            let subjects = self
                .language
                .defined(group, |call| self.language.subject_name(call));
            self.look_at(group, &[], &subjects, cx);
        }
    }
}

impl RepeatedSubjectCall {
    /// Whether the block has a call like one before it in the example.
    fn repeats_call(&self, block: Node<'_>) -> bool {
        let mut calls = block.each_node().filter(|it| is_bare(*it) && is_loose(*it));
        let Some(first) = calls.next() else {
            return false;
        };
        let examples = block.ancestors().filter(|it| self.language.is_example(*it));
        let Some(example) = examples.last() else {
            return false;
        };
        let is_repeated = |call: Node<'_>| {
            let mut before = example.each_node().take_while(|it| !it.is(call));
            before.any(|it| is_bare(it) && it.method_name() == call.method_name())
        };
        is_repeated(first) || calls.any(is_repeated)
    }

    /// `detect_offenses_in_block`, which enters these kinds of node alone.
    fn look_at<'a>(
        &self,
        node: Node<'a>,
        names: &[&'a str],
        subjects: &Defined<'a>,
        cx: &mut Cx<'a>,
    ) {
        let all: Vec<&str>;
        let names = match subjects.get(&node.id()) {
            Some(own) => {
                all = [names, own].concat();
                &all
            }
            None => names,
        };
        if self.language.is_example(node) {
            return look_at_example(node, names, cx);
        }
        for child in node.children() {
            if child.is_any(&[Kind::Send, Kind::Def, Kind::Block, Kind::Begin]) {
                self.look_at(child, names, subjects, cx);
            }
        }
    }
}

fn look_at_example<'a>(example: Node<'a>, names: &[&'a str], cx: &mut Cx<'a>) {
    let mut used: Vec<&str> = Vec::new();
    for call in example.body().into_iter().flat_map(Node::each_node) {
        let Some(name) = called(call).filter(|_| is_bare(call)) else {
            continue;
        };
        if name != "subject" && !names.contains(&name) {
            continue;
        }
        if !used.contains(&name) {
            used.push(name);
        } else if is_loose(call) {
            let mut blocks = call.ancestors().filter(|it| it.kind() == Kind::Block);
            if let Some(block) = blocks.find(|it| it.is_method("expect")) {
                cx.offense(block, MSG);
            }
        }
    }
}

fn is_bare(call: Node<'_>) -> bool {
    called(call).is_some() && !call.has_arguments()
}

/// Neither called on nor passed to something.
fn is_loose(call: Node<'_>) -> bool {
    !call.is_chained() && call.parent().is_none_or(|it| it.kind() != Kind::Send)
}
