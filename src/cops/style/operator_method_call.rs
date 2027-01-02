//! Adapted from RuboCop's `style/operator_method_call.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::parentheses::remove_parentheses;
use crate::cops::support::util::{is_space, only};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Slot, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/OperatorMethodCall", |_| Ok(OperatorMethodCall))
}

struct OperatorMethodCall;

impl Cop for OperatorMethodCall {
    fn interests(&self) -> Interests {
        Interests::new().sends(&[
            "|", "^", "&", "<=>", "==", "===", "=~", ">", ">=", "<", "<=", "<<", ">>", "+", "-",
            "*", "/", "%", "**", "!=", "!~",
        ])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(dot) = node.loc(Part::Dot) else {
            return;
        };
        let Some(argument) = only(node.arguments()) else {
            return;
        };
        if node.receiver().is_some_and(|it| it.kind() == Kind::Const)
            || node.has_block()
            || is_parenthesized_inside_call(node, argument)
            || !can_follow_operator(argument)
        {
            return;
        }
        cx.offense_with_fix(dot, "Redundant dot detected.", |fixer, cx| {
            let Some(operator) = node.selector() else {
                return;
            };
            if let Some(comma) = trailing_comma(node, argument, cx) {
                fixer.remove(comma);
            }
            let is_chained = is_chained(node);
            if is_chained {
                if node.is_parenthesized() {
                    remove_parentheses(fixer, node, cx);
                    fixer.insert_after(operator, " ");
                }
                fixer.wrap(node, "(", ")");
            }
            fixer.replace(dot, " ");
            if operator.end == argument.span().start || !is_chained && node.is_parenthesized() {
                fixer.insert_after(operator, " ");
            }
        });
    }
}

/// `method_call_with_parenthesized_arg?`, which asks for an argument with a first part that
/// isn't `nil`.
fn is_parenthesized_inside_call(node: Node<'_>, argument: Node<'_>) -> bool {
    let first = argument.slots().next();
    node.is_parenthesized()
        && node.parent().is_some_and(|it| it.kind() == Kind::Send)
        && first.is_some_and(|it| !matches!(it, Slot::Nil))
}

/// The opposite of `invalid_syntax_argument?`
fn can_follow_operator(argument: Node<'_>) -> bool {
    let first = match argument.kind() {
        Kind::Hash => argument.first_child(),
        _ => Some(argument),
    };
    !first.is_some_and(|it| {
        it.is_any(&[
            Kind::Splat,
            Kind::Kwsplat,
            Kind::ForwardedArgs,
            Kind::ForwardedRestarg,
            Kind::ForwardedKwrestarg,
            Kind::BlockPass,
        ])
    })
}

fn trailing_comma(node: Node<'_>, argument: Node<'_>, cx: &Cx<'_>) -> Option<Span> {
    let end = node.loc(Part::End).filter(|_| node.is_parenthesized())?;
    let after = Span::new(argument.span().end, end.start);
    let mut at = after.start;
    for line in cx.text(after).split_inclusive('\n') {
        let code = line.trim_start_matches(|c| is_space(c) || c == '\\');
        let start = at + (line.len() - code.len()) as u32;
        if code.starts_with(',') {
            return Some(Span::new(start, start + 1));
        }
        if !code.is_empty() && !code.starts_with('#') {
            return None;
        }
        at += line.len() as u32;
    }
    None
}

fn is_chained(node: Node<'_>) -> bool {
    let parent = node.parent().filter(|it| it.kind().is_call());
    parent.is_some_and(|parent| {
        !parent.first_argument().is_some_and(|it| it.is(node))
            || parent.is_binary_operation() && !parent.is_method("[]")
    })
}
