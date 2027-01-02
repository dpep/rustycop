//! Adapted from RuboCop's `style/negative_array_index.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Literal, Node};

const LENGTHS: [&str; 3] = ["length", "size", "count"];
const PRESERVING: [&str; 4] = ["sort", "reverse", "shuffle", "rotate"];

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/NegativeArrayIndex", |_| Ok(NegativeArrayIndex))
}

struct NegativeArrayIndex;

/// `a.length - 2`
struct FromEnd<'a> {
    of: Option<Node<'a>>,
    index: i64,
}

impl Cop for NegativeArrayIndex {
    fn interests(&self) -> Interests {
        Interests::new().calls(&["[]"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let (Some(array), Some(index)) = (node.receiver(), node.first_argument()) else {
            return;
        };
        let range = match index.kind() {
            Kind::Begin => index.first_child(),
            _ => Some(index),
        };
        if let Some(range) = range.filter(|it| it.is_any(Kind::RANGE)) {
            check_range(array, index, range, cx);
        } else if let Some(from_end) = from_end(index, cx)
            && is_same_array(from_end.of, array)
        {
            let (array, current) = (array.source(), index.source());
            let replacement = format!("-{}", from_end.index);
            let message = format!("Use `{array}[{replacement}]` instead of `{array}[{current}]`.");
            cx.offense_with_fix(index, message, |fixer, _| {
                fixer.replace(index, replacement);
            });
        }
    }
}

fn check_range<'a>(array: Node<'a>, index: Node<'a>, range: Node<'a>, cx: &mut Cx<'a>) {
    let (Some(start), Some(end)) = (range.range_begin(), range.range_end()) else {
        return;
    };
    if !is_preserving(start) {
        return;
    }
    let inner_end = only_child(end).unwrap_or(end);
    let Some(from_end) = from_end(inner_end, cx).filter(|_| is_preserving(array)) else {
        return;
    };
    let Some(of) = from_end.of else {
        cx.hand_over("RuboCop fails on a length without a receiver here");
        return;
    };
    if of.source() != array.source() {
        return;
    }
    let operator = match range.kind() {
        Kind::Erange => "...",
        _ => "..",
    };
    let in_parentheses = |range: String| match index.kind() {
        Kind::Begin => format!("({range})"),
        _ => range,
    };
    let (array, start) = (array.source(), start.source());
    let written = if end.kind() == Kind::Begin {
        end
    } else {
        inner_end
    };
    let current = in_parentheses(format!("{start}{operator}{}", written.source()));
    let replacement = in_parentheses(format!("{start}{operator}-{}", from_end.index));
    let message = format!("Use `{array}[{replacement}]` instead of `{array}[{current}]`.");
    cx.offense_with_fix(end, message, |fixer, _| fixer.replace(index, replacement));
}

/// `extract_inner_end`: what is in parentheses, or is all there is of any other node.
fn only_child(node: Node<'_>) -> Option<Node<'_>> {
    (node.slots().count() == 1)
        .then(|| node.first_child())
        .flatten()
}

/// `length_subtraction?`, of more than nothing
fn from_end<'a>(node: Node<'a>, cx: &mut Cx<'a>) -> Option<FromEnd<'a>> {
    let length = node
        .receiver()
        .filter(|_| node.kind() == Kind::Send && node.is_method("-"))?;
    let is_length = length.kind() == Kind::Send
        && LENGTHS.iter().any(|name| length.is_method(name))
        && !length.has_arguments();
    let mut arguments = node.arguments();
    let number = arguments.next().filter(|_| is_length)?;
    if arguments.next().is_some() {
        return None;
    }
    let of = length.receiver();
    match number.value().filter(|_| number.kind() == Kind::Int)? {
        Literal::Int(index) => (index > 0).then_some(FromEnd { of, index }),
        _ => {
            cx.hand_over("an index past 64 bits");
            None
        }
    }
}

/// `receivers_match?`
fn is_same_array(of: Option<Node<'_>>, array: Node<'_>) -> bool {
    let Some(of) = of else {
        return array.kind() == Kind::SelfRef;
    };
    if !is_preserving(array) || !is_preserving(of) {
        return false;
    }
    if of.source() == array.source() {
        return true;
    }
    base(array).is_some_and(|array| array.source() == base(of).unwrap_or(of).source())
}

/// `extract_base_receiver`: `a` in `a.sort.reverse`
fn base(node: Node<'_>) -> Option<Node<'_>> {
    std::iter::successors(node.receiver(), |it| it.receiver()).last()
}

/// `preserving_method?`: what it calls leaves the length as it is.
fn is_preserving(node: Node<'_>) -> bool {
    let calls = std::iter::successors(Some(node), |it| it.receiver());
    let mut calls = calls.filter(|it| it.receiver().is_some());
    calls.all(|it| PRESERVING.iter().any(|name| it.is_method(name)))
}
