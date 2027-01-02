//! Adapted from RuboCop's `style/redundant_exception.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::heredoc::is_or_comment_in;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/RedundantException", |_config| Ok(RedundantException))
}

struct RedundantException;

impl Cop for RedundantException {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["raise", "fail"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let mut arguments = node.arguments();
        let first = arguments.next().filter(|_| node.receiver().is_none());
        let (Some(first), message, None) = (first, arguments.next(), arguments.next()) else {
            return;
        };
        match message {
            Some(message) => check_arguments(node, first, message, cx),
            None => check_new(node, first, cx),
        }
    }
}

fn is_runtime_error(node: Node<'_>) -> bool {
    node.is_global_const("RuntimeError")
}

/// `raise RuntimeError, a`
fn check_arguments<'a>(raise: Node<'a>, class: Node<'a>, message: Node<'a>, cx: &mut Cx<'a>) {
    if !is_runtime_error(class) || message.kind() == Kind::Nil {
        return;
    }
    let text = "Redundant `RuntimeError` argument can be removed.";
    cx.offense_with_fix(raise, text, |fixer, cx| {
        let before = Span::new(class.span().start, message.span().start);
        if !is_or_comment_in(cx, before) {
            fixer.remove(before);
            fixer.replace(message, as_string(message));
        }
    });
}

/// `raise RuntimeError.new(a)`
fn check_new<'a>(raise: Node<'a>, call: Node<'a>, cx: &mut Cx<'a>) {
    let is_new = call.kind() == Kind::Send
        && call.is_method("new")
        && call.receiver().is_some_and(is_runtime_error)
        && call.arguments().count() == 1;
    let message = call
        .first_argument()
        .filter(|message| is_new && message.kind() != Kind::Nil);
    let Some(message) = message else {
        return;
    };
    let text = "Redundant `RuntimeError.new` call can be replaced with just the message.";
    cx.offense_with_fix(raise, text, |fixer, cx| {
        let before = Span::new(call.span().start, message.span().start);
        let after = Span::new(message.span().end, call.span().end);
        if !is_or_comment_in(cx, before) && !is_or_comment_in(cx, after) {
            fixer.replace(call, as_string(message));
        }
    });
}

fn as_string(message: Node<'_>) -> String {
    use Kind::*;
    let source = message.source();
    let is_simple = match message.kind() {
        Str | Dstr | Xstr => return source.to_owned(),
        Send | Csend => {
            message.is_method("[]")
                || !message.is_operator_method()
                    && (!message.has_arguments() || message.is_parenthesized())
        }
        Lvar | Ivar | Cvar | Gvar | Const | SelfRef | Begin | Array => true,
        kind => kind.is_basic_literal(),
    };
    match is_simple {
        true => format!("{source}.to_s"),
        false => format!("({source}).to_s"),
    }
}
