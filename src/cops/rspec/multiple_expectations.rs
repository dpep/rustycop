//! Adapted from rubocop-rspec's `rspec/multiple_expectations.rb` (MIT, Copyright (c) 2014 Ian MacLeod).

use crate::cops::support::rspec::{Language, called};
use crate::plugin::{
    ConfigError, Cop, CopConfig, CopDef, Cx, Interests, Kind, Node, NodeId, Value,
};

pub(crate) fn def() -> CopDef {
    CopDef::new("RSpec/MultipleExpectations", |config| {
        Ok(MultipleExpectations {
            language: Language::new(config)?,
            max: max(config)?,
        })
    })
}

/// The one limit that may be a string, as the Ruby calls `Integer` with it.
fn max(config: &CopConfig) -> Result<i64, ConfigError> {
    let number = match config.get("Max") {
        None => Some(1),
        Some(Value::Str(text)) => text.parse().ok(),
        Some(_) => return Ok(config.number("Max")? as i64),
    };
    number.ok_or_else(|| ConfigError("Max is not a number".into()))
}

struct MultipleExpectations {
    language: Language,
    max: i64,
}

#[derive(Default)]
struct Found {
    /// Examples with the number of their expectations.
    counts: Vec<(NodeId, i64)>,
    /// What the last example was in, and whether all of that is outside of examples.
    around: Option<(NodeId, bool)>,
}

impl Cop for MultipleExpectations {
    fn interests(&self) -> Interests {
        let names: Vec<&str> = self.language.expectations.iter().collect();
        Interests::new()
            .sends(&names)
            .plain_blocks_of(&["aggregate_failures"])
    }

    /// The Ruby starts from the examples, and looks into all of their code.
    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let counts = match node.kind() {
            Kind::Block => is_aggregate(node),
            _ => called(node).is_some(),
        };
        if !counts {
            return;
        }
        let mut around = Some(node);
        while let Some(it) = around {
            if !it.is(node) && is_aggregate(it) {
                return;
            }
            around = it.parent();
            if self.language.is_example(it) {
                let found = cx.state::<Found>();
                let mut counts = found.counts.iter_mut().rev();
                match counts.find(|(example, _)| *example == it.id()) {
                    Some((_, count)) => *count += 1,
                    None => found.counts.push((it.id(), 1)),
                }
                if around.is_none_or(|around| self.is_outside(around, cx)) {
                    return;
                }
            }
        }
    }

    fn on_end<'a>(&self, cx: &mut Cx<'a>) {
        let max = self.max;
        for (example, count) in std::mem::take(&mut cx.state::<Found>().counts) {
            let example = cx.node(example);
            if count <= max || aggregates_failures(example) {
                continue;
            }
            cx.exclude_limit("Max", count);
            if let Some(call) = example.send_node() {
                let message = format!("Example has too many expectations [{count}/{max}].");
                cx.offense(call, message);
            }
        }
    }
}

impl MultipleExpectations {
    /// Whether neither this node nor one around it is an example. The next example is usually in
    /// the same group.
    fn is_outside<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) -> bool {
        match cx.state::<Found>().around {
            Some((known, is_outside)) if known == node.id() => is_outside,
            _ => {
                let is_outside =
                    !self.language.is_example(node) && !self.language.is_in_example(node);
                cx.state::<Found>().around = Some((node.id(), is_outside));
                is_outside
            }
        }
    }
}

/// `aggregate_failures_block?`
fn is_aggregate(node: Node<'_>) -> bool {
    let call = node.send_node().filter(|_| node.kind() == Kind::Block);
    call.and_then(called) == Some("aggregate_failures")
}

/// Whether the closest metadata that says something about it turns it on.
fn aggregates_failures(example: Node<'_>) -> bool {
    let around = std::iter::once(example).chain(example.ancestors());
    around
        .filter(|node| node.kind() == Kind::Block)
        .find_map(|block| metadata(block.send_node()?))
        .unwrap_or(false)
}

fn metadata(call: Node<'_>) -> Option<bool> {
    let is_name = |it: Node<'_>| it.kind() == Kind::Sym && it.name() == Some("aggregate_failures");
    if call.kind() != Kind::Send {
        return None;
    }
    if call.arguments().any(is_name) {
        return Some(true);
    }
    let hash = call.last_argument().filter(|it| it.kind() == Kind::Hash)?;
    let pairs = hash.children().filter(|it| it.kind() == Kind::Pair);
    let values = pairs.filter(|pair| pair.key().is_some_and(is_name));
    let is_true = |pair: Node<'_>| pair.pair_value().is_some_and(|it| it.kind() == Kind::True);
    values.map(is_true).reduce(|any, one| any || one)
}
