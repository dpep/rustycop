//! Adapted from RuboCop's `style/map_compact_with_conditional_block.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::directive_comment::is_disabled_in;
use crate::cops::support::ignored_node::{ignore_node, is_part_of_ignored_node};
use crate::cops::support::util::only;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new(NAME, |_| Ok(MapCompactWithConditionalBlock))
}

struct MapCompactWithConditionalBlock;

const NAME: &str = "Style/MapCompactWithConditionalBlock";

impl Cop for MapCompactWithConditionalBlock {
    fn interests(&self) -> Interests {
        Interests::new().calls(&["compact", "filter_map"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let before = node.receiver().and_then(Filter::of);
        let is_compact = node.is_method("compact");
        let (filter, block) = match before {
            Some(filter) if is_compact && !node.has_arguments() => (filter, node.receiver()),
            Some(_) => return,
            None => match node.parent().and_then(Filter::of) {
                Some(filter) if !is_compact => (filter, node.parent()),
                _ => return,
            },
        };
        let Some(name) = block.and_then(Node::send_node).and_then(Node::selector) else {
            return;
        };
        let (at, current) = match is_compact {
            true => {
                let current = format!("{} {{ ... }}.compact", cx.text(name));
                (name.to(node.span()), current)
            }
            false => {
                let end = node.parent().unwrap_or(node).span();
                (name.to(end), "filter_map { ... }".to_owned())
            }
        };
        let method = match filter.keeps_matches() {
            Ok(Some(true)) => "select",
            Ok(Some(false)) => "reject",
            Ok(None) => return,
            Err(reason) => return cx.hand_over(reason),
        };
        // RuboCop's correction of a part of what it corrected leaves the cop.
        if is_part_of_ignored_node(cx, node) && !is_disabled_in(at, NAME, cx) {
            return;
        }
        let message = format!("Replace `{current}` with `{method}`.");
        cx.offense_with_fix(at, message, |fixer, cx| {
            let (item, condition) = (filter.item.source(), filter.condition.source());
            fixer.replace(at, format!("{method} {{ |{item}| {condition} }}"));
            ignore_node(cx, node);
        });
    }
}

/// `conditional_block`: a block that gives its parameter or `nil`
struct Filter<'a> {
    item: Node<'a>,
    condition: Node<'a>,
    given: Node<'a>,
}

impl<'a> Filter<'a> {
    fn of(block: Node<'a>) -> Option<Self> {
        let call = block.send_node().filter(|_| block.kind() == Kind::Block)?;
        let is_map = call.is_method("map") || call.is_method("filter_map");
        let item = only(block.arguments()).filter(|it| it.kind() == Kind::Arg)?;
        if !call.kind().is_call() || !is_map || call.has_arguments() {
            return None;
        }
        let body = block.body()?;
        let (condition, given) = match body.kind() {
            Kind::If => (body, given_in_branch(body)?),
            Kind::Begin => {
                let mut statements = body.children();
                let (guard, last) = (statements.next()?, statements.next()?);
                let is_guard = guard.kind() == Kind::If && statements.is_empty();
                (guard, given_after(guard, last).filter(|_| is_guard)?)
            }
            _ => return None,
        };
        Some(Self {
            item,
            condition: condition.condition()?,
            given,
        })
    }

    /// Whether the parameter is given when the condition is true. `None` if it is something
    /// else that is given, or for an `elsif`.
    fn keeps_matches(&self) -> Result<Option<bool>, &'static str> {
        let Some(given_in) = self.given.parent() else {
            return Ok(None);
        };
        let is_elsif = self.condition.parent().is_some_and(Node::is_elsif);
        if self.item.name() != self.given.name() || is_elsif {
            return Ok(None);
        }
        match given_in.kind() {
            Kind::Begin => {
                let guard = self.condition.parent();
                let Some(guard) = guard.filter(|it| it.if_branch().is_some()) else {
                    return Err("a guard with its `next` after `else`");
                };
                let has_value = guard.if_branch().is_some_and(Node::has_arguments);
                Ok(Some(has_value == guard.is_if()))
            }
            Kind::Next => Ok(Some(is_true_branch(given_in))),
            _ => Ok(Some(is_true_branch(self.given))),
        }
    }
}

fn is_true_branch(node: Node<'_>) -> bool {
    let branch = node.parent().and_then(|it| it.place(1));
    branch.is_some_and(|it| it.is(node))
}

fn given_in_branch(conditional: Node<'_>) -> Option<Node<'_>> {
    let (yes, no) = (conditional.place(1), conditional.place(2));
    let is = |it: Option<Node<'_>>, kind| it.is_some_and(|it| it.kind() == kind);
    let gives_nil = |it: Option<Kind>| it.is_none_or(|it| it == Kind::Next);
    let variable = |it: Option<Node<'_>>| is(it, Kind::Lvar);
    let (yes_kind, no_kind) = (yes.map(Node::kind), no.map(Node::kind));
    if variable(yes) && gives_nil(no_kind) {
        return yes;
    }
    if variable(no) && gives_nil(yes_kind) {
        return no;
    }
    let gives_nil = |it| gives_nil(it) || it == Some(Kind::Nil);
    next_variable(yes)
        .filter(|_| gives_nil(no_kind))
        .or_else(|| next_variable(no).filter(|_| gives_nil(yes_kind)))
}

fn given_after<'a>(guard: Node<'a>, last: Node<'a>) -> Option<Node<'a>> {
    let branch = match (guard.place(1), guard.place(2)) {
        (Some(only), None) | (None, Some(only)) => only,
        _ => return None,
    };
    match last.kind() {
        Kind::Lvar => (branch.kind() == Kind::Next).then_some(last),
        Kind::Nil => next_variable(Some(branch)),
        _ => None,
    }
}

/// `a` in `next a`
fn next_variable(node: Option<Node<'_>>) -> Option<Node<'_>> {
    let next = node.filter(|it| it.kind() == Kind::Next)?;
    only(next.children()).filter(|it| it.kind() == Kind::Lvar)
}
