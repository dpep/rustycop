//! Adapted from RuboCop's `style/combinable_loops.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::range_help::{Side, Space, with_surrounding_space};
use crate::cops::support::util::{is_space, same_line};
use crate::plugin::{Cop, CopDef, Cx, Fixer, Interests, Kind, Node, Part, Slot, Span};

const NAME: &str = "Style/CombinableLoops";

pub(crate) fn def() -> CopDef {
    CopDef::new(NAME, |_config| Ok(CombinableLoops))
}

struct CombinableLoops;

impl Cop for CombinableLoops {
    fn interests(&self) -> Interests {
        Interests::new().kinds(Kind::ANY_BLOCK).kinds(&[Kind::For])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let is_statement = node
            .parent()
            .is_some_and(|parent| parent.kind() == Kind::Begin);
        if !is_statement || !is_loop(node) {
            return;
        }
        let Some(previous) = node.left_sibling().filter(|it| loops_alike(node, *it)) else {
            return;
        };
        let message = "Combine this loop with the previous loop.";
        cx.offense_with_fix(node, message, |fixer, cx| {
            if takes_same(node, previous, cx) {
                combine(fixer, node, previous, cx);
            }
        });
    }
}

fn is_loop(node: Node<'_>) -> bool {
    let is_each = |name: &str| name.starts_with("each") || name.ends_with("_each");
    node.kind() == Kind::For || node.method_name().is_some_and(is_each)
}

/// Two loops over the same things, neither of them empty.
fn loops_alike(node: Node<'_>, other: Node<'_>) -> bool {
    if node.body().is_none() || other.body().is_none() {
        return false;
    }
    if node.kind() == Kind::For {
        return other.kind() == Kind::For && is_same(node.place(1), other.place(1));
    }
    let (Some(call), Some(other_call)) = (node.send_node(), other.send_node()) else {
        return false;
    };
    other.kind().is_any_block()
        && call.method_name() == other_call.method_name()
        && is_same(call.receiver(), other_call.receiver())
        && call.arguments().count() == other_call.arguments().count()
        && call
            .arguments()
            .zip(other_call.arguments())
            .all(|(a, b)| a.same_code(b))
}

fn is_same(a: Option<Node<'_>>, b: Option<Node<'_>>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => a.same_code(b),
        (a, b) => a.is_none() && b.is_none(),
    }
}

/// Whether the body can go into the other loop: `combinable_blocks?` and
/// `combinable_fors?`.
fn takes_same<'a>(node: Node<'a>, other: Node<'a>, cx: &Cx<'a>) -> bool {
    let may_fail = |it: Node<'_>| {
        let body = it.body();
        body.is_some_and(|body| body.is_any(&[Kind::Rescue, Kind::Ensure]))
    };
    // Of `_1` and `_2`.
    let count = |it: Node<'a>| {
        it.slots().find_map(|slot| match slot {
            Slot::Value(count) => Some(count),
            _ => None,
        })
    };
    let has_same_parameters = match node.kind() {
        Kind::For => is_same(node.place(0), other.place(0)),
        kind => {
            kind == other.kind()
                && count(node) == count(other)
                && is_same(node.args(), other.args())
        }
    };
    has_same_parameters
        && !has_directive_after_opening(node, cx)
        && (node.kind() == Kind::For || !may_fail(node) && !may_fail(other))
}

fn has_directive_after_opening<'a>(node: Node<'a>, cx: &Cx<'a>) -> bool {
    let (Some(opening), Some(body)) = (opening(node), node.body()) else {
        return false;
    };
    let line = cx.line(opening.start);
    if line == body.first_line() {
        return false;
    }
    let comment = cx.comment_on_line(line).map(|comment| cx.text(*comment));
    let trim = |text: &'a str| text.trim_start_matches(is_space);
    comment
        .and_then(|text| trim(text.strip_prefix('#')?).strip_prefix("rubocop"))
        .is_some_and(|rest| trim(rest).starts_with(':'))
}

/// What ends the line that a loop starts with.
fn opening(node: Node<'_>) -> Option<Span> {
    let begin = node.loc(Part::Begin);
    match node.kind() {
        Kind::For => begin.or(node.place(1).map(Node::span)),
        _ => {
            let args = node.args().filter(|args| args.has_span());
            args.map(Node::span).or(begin)
        }
    }
}

fn combine<'a>(fixer: &mut Fixer, node: Node<'a>, previous: Node<'a>, cx: &Cx<'a>) {
    let (Some(previous_end), Some(opening), Some(end)) =
        (previous.loc(Part::End), opening(node), node.loc(Part::End))
    else {
        return;
    };
    let is_apart = !same_line(cx, previous_end, node);
    let before = Space {
        side: Side::Left,
        newlines: is_apart,
        whitespace: is_apart,
        ..Space::default()
    };
    fixer.remove(with_surrounding_space(cx, previous_end, before));
    let after = Space {
        side: Side::Right,
        whitespace: true,
        ..Space::default()
    };
    let opening = Span::new(node.span().start, opening.end);
    fixer.remove(with_surrounding_space(cx, opening, after));

    if node.kind() == Kind::For || is_followed(node, cx) {
        return;
    }
    let end_of_first = match first_combined(node, cx).has_braces() {
        true => "}",
        false => " end",
    };
    fixer.remove(end);
    fixer.insert_before(node.span().at_end(), end_of_first);
}

/// `combined_with_right_sibling?`
fn is_followed<'a>(node: Node<'a>, cx: &Cx<'a>) -> bool {
    node.right_sibling().is_some_and(|next| {
        next.kind().is_any_block()
            && is_reported(next, cx)
            && loops_alike(next, node)
            && takes_same(next, node, cx)
    })
}

/// `first_combined_block`
fn first_combined<'a>(node: Node<'a>, cx: &Cx<'a>) -> Node<'a> {
    let mut first = node.left_sibling().unwrap_or(node);
    while let Some(previous) = first.left_sibling()
        && is_reported(first, cx)
        && loops_alike(first, previous)
        && takes_same(first, previous, cx)
    {
        first = previous;
    }
    first
}

/// No directive turns the cop off on any of its lines.
fn is_reported(node: Node<'_>, cx: &Cx<'_>) -> bool {
    !(node.first_line()..=node.last_line()).any(|line| cx.is_disabled_at(NAME, line))
}
