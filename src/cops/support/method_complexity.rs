//! Scores that a method must stay below: RuboCop's `MethodComplexity`, and what its
//! metrics cops count by.
//!
//! Adapted from RuboCop's `mixin/method_complexity.rb`, `metrics/utils/iterating_block.rb`
//! and `metrics/utils/repeated_csend_discount.rb` (MIT, Copyright (c) Bozhidar Batsov).

use super::allowed_methods::AllowedMethods;
use super::allowed_pattern::AllowedPatterns;
use crate::plugin::{ConfigError, CopConfig, Cx, Interests, Kind, Literal, Node, NodeId, Value};

/// The options of these cops.
#[derive(Debug)]
pub struct MethodLimit {
    pub max: f64,
    methods: AllowedMethods,
    patterns: AllowedPatterns,
}

impl MethodLimit {
    /// # Errors
    /// On a `Max` that isn't a number, or a pattern that isn't a valid regexp.
    pub fn new(config: &CopConfig) -> Result<Self, ConfigError> {
        Ok(Self {
            max: max(config)?,
            methods: AllowedMethods::new(config),
            patterns: AllowedPatterns::new(config)?,
        })
    }

    pub fn interests() -> Interests {
        Interests::new()
            .kinds(Kind::ANY_DEF)
            .blocks_of(&["define_method"])
    }

    /// The name and the body of a method that the limit applies to. The name is not
    /// looked at when `may_exceed` says no.
    pub fn method<'a>(
        &self,
        node: Node<'a>,
        may_exceed: impl FnOnce(Node<'a>) -> bool,
    ) -> Option<(&'a str, Node<'a>)> {
        let name = if node.kind().is_any_def() {
            node.method_name()?
        } else {
            defined_name(node)?
        };
        let body = node.body().filter(|&body| may_exceed(body))?;
        (!self.methods.allow(name) && !self.patterns.allow(name)).then_some((name, body))
    }
}

/// # Errors
/// On a `Max` that isn't a number.
pub fn max(config: &CopConfig) -> Result<f64, ConfigError> {
    match config.get("Max") {
        Some(Value::Int(max)) => Ok(*max as f64),
        Some(Value::Float(max)) => Ok(*max),
        _ => Err(ConfigError("Max is not a number".into())),
    }
}

/// Reports a method, and notes the limit that it would need.
pub fn report<'a>(node: Node<'a>, score: f64, message: String, cx: &mut Cx<'a>) {
    cx.offense_with_fix(node, message, |_, cx| {
        cx.exclude_limit("Max", score.ceil() as i64);
    });
}

/// The `a` of `define_method(:a) { }`.
fn defined_name(block: Node<'_>) -> Option<&str> {
    let call = block.send_node().filter(|call| call.kind() == Kind::Send)?;
    let mut arguments = call.arguments();
    let name = arguments.next().filter(|_| arguments.is_empty())?;
    if !call.is_command("define_method") {
        return None;
    }
    match (name.kind(), name.value()) {
        (Kind::Sym | Kind::Str, Some(Literal::Str(name))) => Some(name),
        _ => None,
    }
}

#[rustfmt::skip]
const ITERATING_METHODS: [&str; 86] = [
    "all?", "any?", "bsearch", "bsearch_index", "chain", "chunk", "chunk_while", "collect",
    "collect!", "collect_concat", "combination", "count", "cycle", "d_permutation",
    "delete_if", "detect", "drop", "drop_while", "each", "each_cons", "each_entry",
    "each_index", "each_key", "each_pair", "each_slice", "each_value", "each_with_index",
    "each_with_object", "entries", "fetch", "fetch_values", "filter", "filter_map", "find",
    "find_all", "find_index", "flat_map", "grep", "grep_v", "group_by", "has_key?", "inject",
    "keep_if", "lazy", "map", "map!", "max", "max_by", "merge", "merge!", "min", "min_by",
    "minmax", "minmax_by", "none?", "one?", "partition", "permutation", "product", "reduce",
    "reject", "reject!", "repeat", "repeated_combination", "reverse_each", "select", "select!",
    "slice_after", "slice_before", "slice_when", "sort", "sort!", "sort_by", "sum", "take",
    "take_while", "tally", "to_h", "transform_keys", "transform_keys!", "transform_values",
    "transform_values!", "uniq", "with_index", "with_object", "zip",
];

/// A `block` or `block_pass` that isn't given to a method known to run it many times:
/// `iterating_block?(node) == false`.
pub fn is_other_block(node: Node<'_>) -> bool {
    let name = match node.kind() {
        Kind::Block => node.method_name(),
        Kind::BlockPass => node.parent().and_then(Node::method_name),
        _ => return false,
    };
    name.is_some_and(|name| ITERATING_METHODS.binary_search(&name).is_err())
}

/// The first `a&.b` for each local variable `a`, as long as it isn't assigned again. Others
/// can't add a branch: RuboCop's `RepeatedCsendDiscount`.
#[derive(Default)]
pub struct SafeNavigations<'a>(Vec<(&'a str, NodeId)>);

impl<'a> SafeNavigations<'a> {
    /// `discount_for_repeated_csend?`
    pub fn is_repeated(&mut self, call: Node<'a>) -> bool {
        let receiver = call.receiver().filter(|on| on.kind() == Kind::Lvar);
        let Some(name) = receiver.and_then(Node::name) else {
            return false;
        };
        match self.0.iter().find(|(known, _)| *known == name) {
            Some((_, first)) => *first != call.id(),
            None => {
                self.0.push((name, call.id()));
                false
            }
        }
    }

    /// `reset_on_lvasgn`
    pub fn forget(&mut self, assignment: Node<'a>) {
        if !self.0.is_empty() {
            self.0.retain(|(name, _)| Some(*name) != assignment.name());
        }
    }
}

/// The score of a body: 1, and what `score` gives each node of a kind that `counts`.
/// Every `csend` goes through the discount.
pub fn complexity<'a>(
    body: Node<'a>,
    counts: impl Fn(Kind) -> bool,
    score: impl Fn(Node<'a>) -> u32,
) -> u32 {
    let mut navigations = SafeNavigations::default();
    let mut total = 1;
    for node in body.each_node() {
        let kind = node.kind();
        if kind == Kind::Lvasgn {
            navigations.forget(node);
        } else if counts(kind)
            && !is_other_block(node)
            && !(kind == Kind::Csend && navigations.is_repeated(node))
        {
            total += score(node);
        }
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_can_be_searched() {
        assert!(ITERATING_METHODS.is_sorted());
    }
}
