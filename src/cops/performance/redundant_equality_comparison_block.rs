//! Adapted from rubocop-performance's `performance/redundant_equality_comparison_block.rb` (MIT, Copyright (c) 2012-26 Bozhidar Batsov).

use crate::cops::support::range_help::from_selector;
use crate::cops::support::util::only;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Value};

pub(crate) fn def() -> CopDef {
    CopDef::new("Performance/RedundantEqualityComparisonBlock", |config| {
        let allows = config.get("AllowRegexpMatch");
        Ok(RedundantEqualityComparisonBlock {
            allows_regexp_match: allows.is_none_or(Value::is_truthy),
        })
    })
    .min_ruby(2, 5)
}

struct RedundantEqualityComparisonBlock {
    allows_regexp_match: bool,
}

impl Cop for RedundantEqualityComparisonBlock {
    fn interests(&self) -> Interests {
        Interests::new().plain_blocks_of(&["all?", "any?", "one?", "none?"])
    }

    fn on_node<'a>(&self, block: Node<'a>, cx: &mut Cx<'a>) {
        let (Some(parameter), Some(body)) = (only(block.arguments()), block.body()) else {
            return;
        };
        let has_comma = |args: Node<'_>| args.source().contains(',');
        let is_comparison = match body.method_name().filter(|_| body.kind() == Kind::Send) {
            Some("==" | "===" | "is_a?" | "kind_of?") => true,
            Some("=~" | "match?") => !self.allows_regexp_match,
            _ => false,
        };
        if !is_comparison || block.args().is_some_and(has_comma) {
            return;
        }
        let Some(argument) = new_argument(parameter.source(), body) else {
            return cx.hand_over("RuboCop fails on a comparison without a receiver or argument");
        };
        let (Some(argument), Some(call)) = (argument, block.send_node()) else {
            return;
        };
        let Some(at) = from_selector(call, block) else {
            return;
        };
        let prefer = format!("{}({argument})", call.method_name().unwrap_or_default());
        let message = format!("Use `{prefer}` instead of block.");
        cx.offense_with_fix(at, message, |fixer, _| fixer.replace(at, prefer));
    }
}

/// What the parameter is compared with, and `Some(None)` if that can't replace the block.
fn new_argument<'a>(parameter: &str, body: Node<'a>) -> Option<Option<&'a str>> {
    let right = body.first_argument()?;
    let left = body.receiver();
    let keeps_block = match body.method_name()? {
        "===" => parameter != right.source(),
        "is_a?" | "kind_of?" => parameter == right.source(),
        _ => right
            .receiver()
            .is_some_and(|it| it.source() == left.map_or("", Node::source)),
    };
    if keeps_block {
        return Some(None);
    }
    let left = left?;
    let other = match (parameter == left.source(), parameter == right.source()) {
        (true, _) => right,
        (false, true) => left,
        (false, false) => return Some(None),
    };
    let is_parameter = |it: Node<'_>| it.source() == parameter;
    let mentions = |argument: Node<'_>| {
        let mut inside = argument.descendants().filter(|it| it.kind() == Kind::Lvar);
        is_parameter(argument) || inside.any(is_parameter)
    };
    let mentions = other.kind() == Kind::Send && other.arguments().any(mentions);
    Some((!mentions).then(|| other.source()))
}
