//! Adapted from RuboCop's `style/partition_instead_of_double_select.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::range_help::{Side, Space, with_surrounding_space};
use crate::plugin::{Cop, CopDef, Cx, Fixer, Interests, Kind, Node};

const CANDIDATES: [&str; 4] = ["select", "filter", "find_all", "reject"];

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/PartitionInsteadOfDoubleSelect", |_| {
        Ok(PartitionInsteadOfDoubleSelect)
    })
}

struct PartitionInsteadOfDoubleSelect;

/// A call, with its block if it has one, and the statement that it is or that assigns it.
#[derive(Clone, Copy)]
struct Selection<'a> {
    call: Node<'a>,
    statement: Node<'a>,
}

/// How the predicates of two selections relate.
#[derive(Clone, Copy, PartialEq)]
enum Pair {
    /// `select` and `reject` with the same one
    Complementary,
    /// Twice the same method, and the second has the `!`
    SecondIsNegated,
    /// Twice the same method, and the first has the `!`
    FirstIsNegated,
}

impl Cop for PartitionInsteadOfDoubleSelect {
    fn interests(&self) -> Interests {
        Interests::new().blocks_of(&CANDIDATES).calls(&CANDIDATES)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if node.kind().is_call() && !takes_block_pass(node) {
            return;
        }
        let Some(second) = selection(node) else {
            return;
        };
        let Some(first) = second.statement.left_sibling().and_then(selection_in) else {
            return;
        };
        let is_same_receiver = match (first.call.receiver(), node.receiver()) {
            (Some(a), Some(b)) => a.same_code(b),
            (a, b) => a.is_none() && b.is_none(),
        };
        if !is_same_receiver {
            return;
        }
        if is_complementary(first.call, node) && has_anonymous_block(first.call, node) {
            cx.hand_over("RuboCop fails on `&` without a name here");
            return;
        }
        let Some(pair) = pair(first.call, node) else {
            return;
        };
        let message = format!(
            "Use `partition` instead of consecutive `{}` and `{}` calls.",
            first.call.method_name().unwrap_or_default(),
            node.method_name().unwrap_or_default(),
        );
        cx.offense_with_fix(second.statement, message, |fixer, cx| {
            correct(fixer, pair, first, second, cx);
        });
    }
}

fn takes_block_pass(call: Node<'_>) -> bool {
    call.last_argument()
        .is_some_and(|it| it.kind() == Kind::BlockPass)
}

/// `node_container`
fn selection(call: Node<'_>) -> Option<Selection<'_>> {
    let is_statement = |it: Node<'_>| it.parent().is_some_and(|it| it.kind() == Kind::Begin);
    let statement = if is_statement(call) {
        call
    } else {
        let parent = call.parent().filter(|it| it.is_assignment());
        parent.filter(|it| is_statement(*it))?
    };
    Some(Selection { call, statement })
}

/// `extract_candidate`
fn selection_in(statement: Node<'_>) -> Option<Selection<'_>> {
    let call = if statement.is_assignment() {
        statement.children().last()?
    } else {
        statement
    };
    let kind = call.kind();
    (kind.is_any_block() || kind.is_call() && takes_block_pass(call))
        .then_some(Selection { call, statement })
}

fn is_select(call: Node<'_>) -> bool {
    CANDIDATES[..3].iter().any(|name| call.is_method(name))
}

fn is_complementary(a: Node<'_>, b: Node<'_>) -> bool {
    is_select(a) && b.is_method("reject") || a.is_method("reject") && is_select(b)
}

/// `&` after a block like `{ |a| a.b }`, whose method's name RuboCop then asks for.
fn has_anonymous_block(a: Node<'_>, b: Node<'_>) -> bool {
    let is_anonymous = |it: Node<'_>| {
        it.last_argument()
            .is_some_and(|it| it.first_child().is_none())
    };
    let fails = |block: Node<'_>, call: Node<'_>| {
        symbol_proc_method(block).is_some() && call.kind().is_call() && is_anonymous(call)
    };
    fails(a, b) || fails(b, a)
}

fn pair(first: Node<'_>, second: Node<'_>) -> Option<Pair> {
    if is_complementary(first, second) {
        return has_same_predicate(first, second).then_some(Pair::Complementary);
    }
    let is_same_method = first.method_name() == second.method_name();
    let has_same_arguments = match (first.args(), second.args()) {
        (Some(a), Some(b)) => a.same_code(b),
        _ => true,
    };
    let is_block = first.kind().is_any_block() && first.kind() == second.kind();
    if !is_same_method || !is_block || !has_same_arguments {
        return None;
    }
    if is_negation(second.body(), first.body()) {
        Some(Pair::SecondIsNegated)
    } else if is_negation(first.body(), second.body()) {
        Some(Pair::FirstIsNegated)
    } else {
        None
    }
}

/// `equivalent_predicate?`
fn has_same_predicate(a: Node<'_>, b: Node<'_>) -> bool {
    let is_same = |a: Option<Node<'_>>, b: Option<Node<'_>>| match (a, b) {
        (Some(a), Some(b)) => a.same_code(b),
        (a, b) => a.is_none() && b.is_none(),
    };
    match (a.kind().is_any_block(), b.kind().is_any_block()) {
        (true, true) => {
            a.kind() == b.kind() && is_same(a.args(), b.args()) && is_same(a.body(), b.body())
        }
        (true, false) => does_what_is_passed(a, b),
        (false, true) => does_what_is_passed(b, a),
        (false, false) => is_same(a.last_argument(), b.last_argument()),
    }
}

/// `{ |a| a.b }` and `&:b`
fn does_what_is_passed(block: Node<'_>, call: Node<'_>) -> bool {
    let passed = call.last_argument().and_then(Node::first_child);
    let symbol = passed.filter(|it| it.kind() == Kind::Sym);
    symbol.is_some_and(|it| it.name() == symbol_proc_method(block))
}

fn symbol_proc_method(block: Node<'_>) -> Option<&str> {
    if block.kind() != Kind::Block {
        return None;
    }
    let mut parameters = block.arguments();
    let parameter = parameters.next().filter(|it| it.kind() == Kind::Arg)?;
    let call = block.body().filter(|it| it.kind() == Kind::Send)?;
    let receiver = call.receiver().filter(|it| it.kind() == Kind::Lvar)?;
    let is_plain = parameters.next().is_none() && !call.has_arguments();
    (is_plain && receiver.name() == parameter.name())
        .then(|| call.method_name())
        .flatten()
}

/// `!a` and `a`
fn is_negation(negated: Option<Node<'_>>, body: Option<Node<'_>>) -> bool {
    let negation = negated.filter(|it| it.kind() == Kind::Send && it.is_method("!"));
    let receiver = negation.and_then(Node::receiver);
    receiver
        .zip(body)
        .is_some_and(|(receiver, body)| receiver.same_code(body))
}

/// `a` in `a = b.select { }`
fn variable(selection: Selection<'_>) -> Option<&str> {
    let assignment = Some(selection.statement).filter(|it| it.kind() == Kind::Lvasgn);
    assignment.and_then(Node::name)
}

fn correct(
    fixer: &mut Fixer,
    pair: Pair,
    first: Selection<'_>,
    second: Selection<'_>,
    cx: &Cx<'_>,
) {
    let (Some(first_name), Some(second_name)) = (variable(first), variable(second)) else {
        return;
    };
    let (call, is_first_true) = match pair {
        Pair::Complementary if is_select(first.call) => (first.call, true),
        Pair::Complementary => (second.call, false),
        Pair::SecondIsNegated => (first.call, is_select(first.call)),
        Pair::FirstIsNegated => (second.call, !is_select(first.call)),
    };
    let (selected, rejected) = if is_first_true {
        (first_name, second_name)
    } else {
        (second_name, first_name)
    };
    let Some(selector) = call.send_node().unwrap_or(call).selector() else {
        return;
    };
    let (source, start) = (call.source(), call.span().start);
    let (before, after) = (
        &source[..(selector.start - start) as usize],
        &source[(selector.end - start) as usize..],
    );
    let partition = format!("{selected}, {rejected} = {before}partition{after}");
    fixer.replace(first.statement, partition);
    let left = Space {
        side: Side::Left,
        ..Space::default()
    };
    fixer.remove(with_surrounding_space(cx, second.statement, left));
}
