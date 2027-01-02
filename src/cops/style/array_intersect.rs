//! Adapted from RuboCop's `style/array_intersect.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::heredoc::ends_of;
use crate::cops::support::util::only_parameter;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Literal, Node, Part, Value};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/ArrayIntersect", |config| {
        let active_support = config.all_cops("ActiveSupportExtensionsEnabled");
        Ok(ArrayIntersect {
            has_active_support: active_support.is_some_and(Value::is_truthy),
        })
    })
    .min_ruby(3, 1)
}

struct ArrayIntersect {
    has_active_support: bool,
}

impl Cop for ArrayIntersect {
    fn interests(&self) -> Interests {
        Interests::new()
            .sends(&["&"])
            .calls(&["intersection"])
            .blocks_of(&["any?", "none?"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if node.kind().is_any_block() {
            check_block(node, cx);
            return;
        }
        let mut arguments = node.arguments();
        let argument = arguments.next().filter(|_| arguments.is_empty());
        let Some((receiver, argument)) = node.receiver().zip(argument) else {
            return;
        };
        let common = match node.is_method("&") {
            true => node.parent().filter(|it| is_only_in_parentheses(*it)),
            false => Some(node),
        };
        let Some((check, call)) = common.and_then(|common| self.check(common)) else {
            return;
        };
        let is_straight = matches!(
            check.method_name(),
            Some("present?" | "any?" | ">" | "positive?" | "!=")
        );
        if check.has_block() || !is_straight && call.is_safe_navigation() {
            return;
        }
        report(check, [receiver, argument], call, is_straight, cx);
    }
}

impl ArrayIntersect {
    /// The call that asks whether two arrays have anything in common, and the one that is made
    /// on what they have in common: `.size` in `(a & b).size > 0`.
    fn check<'a>(&self, common: Node<'a>) -> Option<(Node<'a>, Node<'a>)> {
        let on = |it: Node<'a>| it.parent().filter(|_| it.is_chained());
        let call = on(common)?;
        if call.has_arguments() {
            return None;
        }
        match call.method_name()? {
            "any?" | "empty?" | "none?" => return Some((call, call)),
            "present?" | "blank?" if self.has_active_support => return Some((call, call)),
            "count" | "length" | "size" => {}
            _ => return None,
        }
        let check = on(call)?;
        let mut arguments = check.arguments();
        let number = arguments.next();
        let is_known = match check.method_name()? {
            ">" | "!=" | "==" => {
                number.and_then(Node::value) == Some(Literal::Int(0)) && arguments.is_empty()
            }
            "positive?" | "zero?" => number.is_none(),
            _ => false,
        };
        is_known.then_some((check, call))
    }
}

fn is_only_in_parentheses(node: Node<'_>) -> bool {
    node.kind() == Kind::Begin && node.children().count() == 1
}

/// `any_none_block_intersection`: `a.any? { |it| b.member?(it) }`
fn check_block<'a>(node: Node<'a>, cx: &mut Cx<'a>) {
    let (Some(call), Some(body)) = (node.send_node(), node.body()) else {
        return;
    };
    let (Some(parameter), Some(argument)) = (only_parameter(node), body.receiver()) else {
        return;
    };
    let mut elements = body.arguments();
    let element = elements.next().filter(|_| elements.is_empty());
    let is_parameter = |it: Node<'_>| it.kind() == Kind::Lvar && it.name() == Some(parameter);
    if body.kind() != Kind::Send
        || !element.is_some_and(is_parameter)
        || !(body.is_method("member?")
            || body.is_method("include?") && argument.kind() == Kind::Array)
        || !call.kind().is_call()
        || call.has_arguments()
    {
        return;
    }
    let is_straight = call.is_method("any?");
    if !is_straight && call.is_safe_navigation() {
        return;
    }
    let Some(receiver) = call.receiver() else {
        cx.hand_over("RuboCop fails on `any?` without a receiver");
        return;
    };
    report(node, [receiver, argument], call, is_straight, cx);
}

fn report<'a>(
    node: Node<'a>,
    arrays: [Node<'a>; 2],
    call: Node<'a>,
    is_straight: bool,
    cx: &mut Cx<'a>,
) {
    let Some(dot) = call.loc(Part::Dot) else {
        return;
    };
    let [receiver, argument] = arrays.map(Node::source);
    let (bang, dot) = (if is_straight { "" } else { "!" }, cx.text(dot));
    let replacement = format!("{bang}{receiver}{dot}intersect?({argument})");
    let message = format!("Use `{replacement}` instead of `{}`.", node.source());
    cx.offense_with_fix(node, message, |fixer, cx| {
        if !arrays.iter().any(|it| loses_heredoc(*it, node, cx)) {
            fixer.replace(node, replacement);
        }
    });
}

/// `drops_heredoc?`
fn loses_heredoc(array: Node<'_>, node: Node<'_>, cx: &Cx<'_>) -> bool {
    let lost = array.last_line() + 1..=node.last_line();
    ends_of(array).any(|end| lost.contains(&cx.line(end.start)))
}
