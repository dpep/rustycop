//! Adapted from RuboCop's `style/not.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::range_help::{Side, Space, with_surrounding_space};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/Not", |_config| Ok(Not))
}

struct Not;

impl Cop for Not {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["!"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let receiver = node.receiver().filter(|_| node.is_prefix_not());
        let (Some(receiver), Some(selector)) = (receiver, node.selector()) else {
            return;
        };
        cx.offense_with_fix(selector, "Use `!` instead of `not`.", |fixer, cx| {
            let space = Space {
                side: Side::Right,
                ..Space::default()
            };
            let at = with_surrounding_space(cx, selector, space);
            let opposite = receiver.selector().zip(opposite(receiver));
            if let Some((selector, opposite)) = opposite {
                fixer.remove(at);
                fixer.replace(selector, opposite);
            } else if needs_parentheses(receiver) {
                fixer.replace(at, "!(");
                fixer.insert_after(node, ")");
            } else {
                fixer.replace(at, "!");
            }
        });
    }
}

fn opposite(comparison: Node<'_>) -> Option<&'static str> {
    let method = comparison.method_name();
    Some(match method.filter(|_| comparison.kind() == Kind::Send)? {
        "==" => "!=",
        "!=" => "==",
        "<=" => ">",
        ">" => "<=",
        "<" => ">=",
        ">=" => "<",
        _ => return None,
    })
}

fn needs_parentheses(node: Node<'_>) -> bool {
    use Kind::*;
    match node.kind() {
        And | Or | Irange | Erange | Iflipflop | Eflipflop => true,
        If => node.is_ternary(),
        Send if node.is_binary_operation() => true,
        Send if node.is_unary_operation() && node.is_method("~") => true,
        _ => node.is_assignment(),
    }
}
