//! Adapted from RuboCop's `lint/unmodified_reduce_accumulator.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::util::argument_list;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Literal, Node, Slot};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/UnmodifiedReduceAccumulator", |_| {
        Ok(UnmodifiedReduceAccumulator)
    })
}

struct UnmodifiedReduceAccumulator;

/// A parameter's name, if it has one.
type Name<'a> = Option<&'a str>;

impl Cop for UnmodifiedReduceAccumulator {
    fn interests(&self) -> Interests {
        Interests::new().blocks_of(&["reduce", "inject"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let (Some(body), Some((accumulator, element))) = (node.body(), parameters(node)) else {
            return;
        };
        let Some(values) = return_values(node, body) else {
            return;
        };
        let method = node.method_name().unwrap_or_default();
        let mut elements = values.iter();
        if let Some(value) = elements.find(|it| is_element_of(**it, accumulator, element)) {
            let message = format!("Do not return an element of the accumulator in `{method}`.");
            cx.offense(*value, message);
            return;
        }
        if values.iter().any(|value| uses(*value, accumulator)) || modifies(body, element) {
            return;
        }
        let accumulator = accumulator.unwrap_or_default();
        for value in values.into_iter().filter(|it| is_only(*it, element)) {
            let message =
                format!("Ensure the accumulator `{accumulator}` will be modified by `{method}`.");
            cx.offense(value, message);
        }
    }
}

/// The accumulator and the element.
fn parameters(block: Node<'_>) -> Option<(Name<'_>, Name<'_>)> {
    match block.kind() {
        Kind::Block => {
            let mut parameters = argument_list(block.args()?);
            Some((parameters.next()?.name(), parameters.next()?.name()))
        }
        Kind::Numblock => {
            let is_one = |slot| matches!(slot, Slot::Value(Literal::Int(1)));
            (!block.slots().any(is_one)).then_some((Some("_1"), Some("_2")))
        }
        _ => None,
    }
}

/// What the block returns at its end, and with `next` and `break`. `None` if it ends in `()`.
fn return_values<'a>(block: Node<'a>, body: Node<'a>) -> Option<Vec<Node<'a>>> {
    let last = match body.kind() {
        Kind::Begin => body.children().last()?,
        _ => body,
    };
    let mut values = vec![last];
    let exits = body.descendants();
    for exit in exits.filter(|it| it.is_any(&[Kind::Next, Kind::Break])) {
        let around = exit.ancestors().find(|it| it.kind().is_any_block());
        if around.is_some_and(|it| it.is(block)) {
            values.extend(exit.first_argument());
        }
    }
    Some(values)
}

fn is_variable(node: Node<'_>, name: Name<'_>) -> bool {
    node.kind() == Kind::Lvar && name.is_some() && node.name() == name
}

/// `a[b]` or `a[b] = c`, but not `a[element]`
fn is_element_of(value: Node<'_>, accumulator: Name<'_>, element: Name<'_>) -> bool {
    let is_assigned = value.is_method("[]=");
    value.kind() == Kind::Send
        && (is_assigned || value.is_method("[]"))
        && value
            .receiver()
            .is_some_and(|it| is_variable(it, accumulator))
        && (is_assigned || !value.arguments().any(|it| uses(it, element)))
}

/// `lvar_used?`
fn uses(node: Node<'_>, name: Name<'_>) -> bool {
    match node.kind() {
        Kind::Lvar => is_variable(node, name),
        Kind::Lvasgn => name.is_some() && node.name() == name,
        Kind::Send => {
            node.is_method("<<") && node.receiver().is_some_and(|it| is_variable(it, name))
        }
        Kind::Dstr => interpolated(node).is_some_and(|it| is_variable(it, name)),
        _ => false,
    }
}

/// `b` in `"#{b}"`
fn interpolated(string: Node<'_>) -> Option<Node<'_>> {
    let part = only_child(string).filter(|it| it.kind() == Kind::Begin);
    only_child(part?)
}

fn only_child(node: Node<'_>) -> Option<Node<'_>> {
    let mut children = node.children();
    let first = children.next()?;
    children.next().is_none().then_some(first)
}

/// `element_modified?`
fn modifies(body: Node<'_>, element: Name<'_>) -> bool {
    use Kind::*;
    let is_named = |it: Node<'_>| element.is_some() && it.name() == element;
    body.each_node().any(|node| match node.kind() {
        Send => {
            let takes_element = |it: Node<'_>| it.each_node().any(|it| is_variable(it, element));
            let is_called_with = !node.is_method("[]")
                && !node.is_method("[]=")
                && node.arguments().count() > 1
                && node.arguments().any(takes_element);
            is_called_with
                || node.receiver().is_some_and(|it| is_variable(it, element))
                    && node
                        .arguments()
                        .any(|it| it.is_any(&[Ivar, Gvar, Cvar, Lvar, Send]))
        }
        Lvasgn => node.rhs().is_some() && is_named(node),
        OpAsgn | OrAsgn | AndAsgn => {
            let variable = node.lhs().filter(|it| it.kind() == Lvasgn);
            variable.is_some_and(is_named)
        }
        _ => false,
    })
}

/// Whether the element is all that a value is made of: the opposite of `acceptable_return?`.
fn is_only(value: Node<'_>, element: Name<'_>) -> bool {
    use Kind::*;
    let mut uses_element = false;
    for node in value.each_node() {
        let variable = match node.kind() {
            Ivar | Gvar | Cvar | Lvar | Lvasgn | Ivasgn | Gvasgn | Cvasgn => node,
            Send => match node.receiver() {
                Some(it) if node.is_method("<<") && it.is_any(Kind::VARIABLE) => it,
                _ if !node.has_arguments() => return false,
                _ => continue,
            },
            Dstr => match interpolated(node) {
                Some(it) if it.is_any(Kind::VARIABLE) => it,
                _ => continue,
            },
            Masgn => return false,
            Casgn if node.namespace().is_some() => return false,
            OpAsgn | OrAsgn | AndAsgn => match node.lhs() {
                Some(it) if it.is_any(&[Lvasgn, Ivasgn, Gvasgn, Cvasgn]) => it,
                _ => continue,
            },
            _ => continue,
        };
        if element.is_none() || variable.name() != element {
            return false;
        }
        uses_element = true;
    }
    uses_element
}
