//! Adapted from RuboCop's `style/float_division.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::plugin::{Cop, CopDef, Cx, Fixer, Interests, Kind, Node, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/FloatDivision", |config| {
        let styles = [
            ("left_coerce", Coerces::Left),
            ("right_coerce", Coerces::Right),
            ("single_coerce", Coerces::One),
            ("fdiv", Coerces::WithFdiv),
        ];
        Ok(FloatDivision {
            style: EnforcedStyle::new(config, &styles)?.chosen(),
        })
    })
}

#[derive(Clone, Copy, PartialEq)]
enum Coerces {
    Left,
    Right,
    One,
    WithFdiv,
}

struct FloatDivision {
    style: Coerces,
}

impl Cop for FloatDivision {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["/"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(left) = node.receiver() else {
            return;
        };
        let mut arguments = node.arguments();
        let Some(right) = arguments.next() else {
            cx.hand_over("RuboCop fails on a `/` without an argument");
            return;
        };
        if arguments.next().is_some() || [left, right].iter().any(|it| is_of_match(*it)) {
            return;
        }
        let coerces = (is_to_f(left), is_to_f(right));
        let (is_wrong, message) = match self.style {
            Coerces::Left => (coerces.1, "Prefer using `.to_f` on the left side."),
            Coerces::Right => (coerces.0, "Prefer using `.to_f` on the right side."),
            Coerces::One => (
                coerces.0 && coerces.1,
                "Prefer using `.to_f` on one side only.",
            ),
            Coerces::WithFdiv => (
                coerces.0 || coerces.1,
                "Prefer using `fdiv` for float divisions.",
            ),
        };
        if !is_wrong || self.has_comment(left, right, cx) {
            return;
        }
        cx.offense_with_fix(node, message, |fixer, _| match self.style {
            Coerces::Left | Coerces::One => {
                add_to_f(fixer, left);
                remove_to_f(fixer, right);
            }
            Coerces::Right => {
                remove_to_f(fixer, left);
                add_to_f(fixer, right);
            }
            Coerces::WithFdiv => {
                remove_to_f(fixer, left);
                let has_parentheses = right.kind() == Kind::Begin;
                let name = if has_parentheses { ".fdiv" } else { ".fdiv(" };
                fixer.replace(Span::new(left.span().end, right.span().start), name);
                remove_to_f(fixer, right);
                if !has_parentheses {
                    fixer.insert_after(right, ")");
                }
            }
        });
    }
}

impl FloatDivision {
    /// `comment_before_to_f?`: whether the fix would remove a comment.
    fn has_comment(&self, left: Node<'_>, right: Node<'_>, cx: &Cx<'_>) -> bool {
        let has = |start: u32, end: u32| !cx.comments_in(Span::new(start, end)).is_empty();
        let loses = |operand: Node<'_>| {
            let parts = operand.receiver().zip(operand.selector());
            is_to_f(operand)
                && parts.is_some_and(|(number, name)| has(number.span().end, name.start))
        };
        match self.style {
            Coerces::Left | Coerces::One => loses(right),
            Coerces::Right => loses(left),
            Coerces::WithFdiv => {
                has(left.span().end, right.span().start) || loses(left) || loses(right)
            }
        }
    }
}

fn is_to_f(node: Node<'_>) -> bool {
    node.kind() == Kind::Send
        && node.is_method("to_f")
        && node.receiver().is_some()
        && !node.has_arguments()
}

/// `$1.to_f`, or another call on it.
fn is_of_match(operand: Node<'_>) -> bool {
    let Some(receiver) = operand.receiver() else {
        return false;
    };
    let is_last_match = || {
        receiver.kind() == Kind::Send
            && receiver.is_method("last_match")
            && receiver
                .receiver()
                .is_some_and(|it| it.is_global_const("Regexp"))
            && receiver.arguments().count() == 1
            && receiver
                .first_argument()
                .is_some_and(|it| it.kind() == Kind::Int)
    };
    receiver.kind() == Kind::NthRef || is_last_match()
}

fn add_to_f(fixer: &mut Fixer, node: Node<'_>) {
    if !(node.kind() == Kind::Send && node.is_method("to_f")) {
        fixer.insert_after(node, ".to_f");
    }
}

fn remove_to_f(fixer: &mut Fixer, node: Node<'_>) {
    if let (true, Some(number), Some(name)) = (is_to_f(node), node.receiver(), node.selector()) {
        fixer.remove(Span::new(number.span().end, name.end));
    }
}
