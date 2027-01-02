//! Adapted from rubocop-rspec's `rspec/multiple_memoized_helpers.rb` (MIT, Copyright (c) 2014 Ian MacLeod).

use crate::cops::support::rspec::{Language, is_on_rspec};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, NodeId};
use rustc_hash::FxHashMap;

pub(crate) fn def() -> CopDef {
    CopDef::new("RSpec/MultipleMemoizedHelpers", |config| {
        Ok(MultipleMemoizedHelpers {
            language: Language::new(config)?,
            max: config.limit("Max")?,
            allows_subject: config.is_on("AllowSubject"),
        })
    })
}

struct MultipleMemoizedHelpers {
    language: Language,
    max: i64,
    allows_subject: bool,
}

/// What defines helpers, by the outermost block that counts them as its own. Every group in that
/// block has them.
#[derive(Default)]
struct Helpers(FxHashMap<NodeId, Vec<NodeId>>);

#[derive(Default)]
struct Groups(Vec<NodeId>);

impl Cop for MultipleMemoizedHelpers {
    fn interests(&self) -> Interests {
        let language = &self.language;
        let groups: Vec<&str> = language.groups().collect();
        let helpers = language.helpers.iter();
        let subjects = language.subjects.iter().filter(|_| !self.allows_subject);
        let names: Vec<&str> = helpers.chain(subjects).collect();
        Interests::new().plain_blocks_of(&groups).sends(&names)
    }

    /// The Ruby looks for the helpers of a group in all blocks around it.
    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let language = &self.language;
        if node.kind() == Kind::Block {
            if node.send_node().is_some_and(is_on_rspec) {
                cx.state::<Groups>().0.push(node.id());
            }
            return;
        }
        let is_helper = |it: Node<'_>| language.is_let(it);
        let is_subject = |it: Node<'_>| !self.allows_subject && language.is_subject(it);
        let helper = [Some(node), node.block_node()].into_iter().flatten();
        for helper in helper {
            if is_helper(helper) {
                note(language, helper, is_helper, cx);
            }
            if is_subject(helper) {
                note(language, helper, is_subject, cx);
            }
        }
    }

    fn on_end<'a>(&self, cx: &mut Cx<'a>) {
        let helpers = std::mem::take(&mut cx.state::<Helpers>().0);
        if helpers.is_empty() {
            return;
        }
        for group in std::mem::take(&mut cx.state::<Groups>().0) {
            let group = cx.node(group);
            let around = std::iter::once(group).chain(group.ancestors());
            let all: Vec<NodeId> = around
                .filter_map(|block| helpers.get(&block.id()))
                .flatten()
                .copied()
                .collect();
            if all.len() as i64 <= self.max {
                continue;
            }
            let mut names: Vec<Option<Node<'a>>> = Vec::new();
            for helper in all {
                let name = self.name(cx.node(helper));
                let is_same = |known: &Option<Node<'a>>| match (*known, name) {
                    (Some(known), Some(name)) => known.same_code(name),
                    (None, None) => true,
                    _ => false,
                };
                if !names.iter().any(is_same) {
                    names.push(name);
                }
            }
            let (count, max) = (names.len() as i64, self.max);
            if count > max {
                cx.exclude_limit("Max", count);
                let message =
                    format!("Example group has too many memoized helpers [{count}/{max}]");
                cx.offense(group, message);
            }
        }
    }
}

impl MultipleMemoizedHelpers {
    /// `variable_name`: those without one count as one together.
    fn name<'a>(&self, helper: Node<'a>) -> Option<Node<'a>> {
        let call = helper.send_node().unwrap_or(helper);
        let kinds = [Kind::Sym, Kind::Dsym, Kind::Str, Kind::Dstr];
        call.first_argument().filter(|name| name.is_any(&kinds))
    }
}

/// Helpers are those of every block around them, up to a group, an example or another helper.
fn note<'a>(
    language: &Language,
    helper: Node<'a>,
    is_helper: impl Fn(Node<'a>) -> bool,
    cx: &mut Cx<'a>,
) {
    let mut outermost = None;
    for around in helper.ancestors() {
        let ends =
            language.changes_scope(around) || language.is_example(around) || is_helper(around);
        if around.kind() == Kind::Block {
            outermost = Some(around);
        }
        if ends {
            break;
        }
    }
    if let Some(block) = outermost {
        let helpers = &mut cx.state::<Helpers>().0;
        helpers.entry(block.id()).or_default().push(helper.id());
    }
}
