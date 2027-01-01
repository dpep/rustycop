//! Adapted from RuboCop's `style/each_with_object.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::range_help::by_whole_lines_with_newline;
use crate::cops::support::util::is_space;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Literal, Node, Slot};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/EachWithObject", |_config| Ok(EachWithObject))
}

struct EachWithObject;

impl Cop for EachWithObject {
    fn interests(&self) -> Interests {
        Interests::new().blocks_of(&["inject", "reduce"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(call) = node.send_node() else {
            return;
        };
        let (Some(initial), Some(selector)) = (call.first_argument(), call.selector()) else {
            return;
        };
        if initial.right_sibling().is_some() || initial.kind().is_basic_literal() {
            return;
        }
        let Some((body, returned)) = node
            .body()
            .and_then(|body| Some((body, returned_accumulator(body)?)))
        else {
            return;
        };
        let parameters = match node.kind() {
            Kind::Block => {
                let parameters: Vec<Node<'_>> = node.arguments().collect();
                let &[accumulator, element] = &parameters[..] else {
                    return;
                };
                if accumulator.name() != returned.name() || is_assigned(accumulator, body) {
                    return;
                }
                Some((accumulator, element))
            }
            Kind::Numblock => {
                let is_two = |slot| matches!(slot, Slot::Value(Literal::Int(2)));
                if returned.source() != "_1" || !node.slots().any(is_two) {
                    return;
                }
                None
            }
            _ => return,
        };
        let method = cx.text(selector);
        let message = format!("Use `each_with_object` instead of `{method}`.");
        cx.offense_with_fix(selector, message, |fixer, cx| {
            fixer.replace(selector, "each_with_object");
            if let Some((accumulator, element)) = parameters {
                fixer.replace(accumulator, element.source());
                fixer.replace(element, accumulator.source());
                let line = by_whole_lines_with_newline(cx, returned);
                let is_alone = cx.text(line).trim_matches(is_space) == returned.source();
                fixer.remove(if is_alone { line } else { returned.span() });
                return;
            }
            for variable in body.descendants().filter(|it| it.kind() == Kind::Lvar) {
                match variable.source() {
                    "_1" => fixer.replace(variable, "_2"),
                    "_2" => fixer.replace(variable, "_1"),
                    _ => {}
                }
            }
        });
    }
}

/// The variable that the block ends with, unless a `next` passes on something else.
fn returned_accumulator(body: Node<'_>) -> Option<Node<'_>> {
    let last = match body.kind() {
        Kind::Begin => body.children().last()?,
        _ => body,
    };
    if last.kind() != Kind::Lvar {
        return None;
    }
    let passes_other = |jump: Node<'_>| {
        let mut values = jump.children();
        let is_same = values.next().is_some_and(|value| value.same_code(last));
        !(is_same && values.next().is_none())
    };
    let mut jumps = body.descendants().filter(|it| it.kind() == Kind::Next);
    (!jumps.any(|jump| passes_other(jump) && goes_to_end_of(body, jump))).then_some(last)
}

/// Whether the body is that of the block or loop that a `next` is for.
fn goes_to_end_of(body: Node<'_>, jump: Node<'_>) -> bool {
    let mut inside = std::iter::successors(Some(jump), |node| node.parent());
    let target = inside.find(|node| {
        node.parent().is_some_and(|parent| {
            (parent.kind().is_any_block() || parent.is_any(Kind::LOOP))
                && parent.body().is_some_and(|body| body.is(*node))
        })
    });
    target.is_some_and(|target| target.is(body))
}

/// `accumulator_param_assigned_to?`
fn is_assigned(accumulator: Node<'_>, body: Node<'_>) -> bool {
    let mut assignments = body.descendants().filter(|it| it.kind() == Kind::Lvasgn);
    assignments.any(|assignment| assignment.name() == accumulator.name())
}
