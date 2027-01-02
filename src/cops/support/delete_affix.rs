//! `a.sub(/\Ab/, '')` and `a.sub(/b\z/, '')`: what rubocop-performance's `DeletePrefix` and `DeleteSuffix` share.

use super::regexp_metacharacter::{NO_TEXT, call_with_text};
use crate::plugin::{Cx, Kind, Literal, Node};

/// `a` of `b.sub(a, '')`
pub fn replaced_by_nothing(call: Node<'_>) -> Option<Node<'_>> {
    let mut arguments = call.arguments();
    let (regexp, by) = (arguments.next()?, arguments.next()?);
    let is_empty = by.kind() == Kind::Str && matches!(by.value(), Some(Literal::Str("")));
    (is_empty && arguments.next().is_none()).then_some(regexp)
}

/// The offense of such a call, and its fix: `prefer` with this text
pub fn report<'a>(node: Node<'a>, prefer: &'static str, text: &str, cx: &mut Cx<'a>) {
    let (Some(string), Some(selector)) = (node.receiver(), node.selector()) else {
        return;
    };
    let current = node.method_name().unwrap_or_default();
    let prefer = match current.ends_with('!') {
        true => format!("{prefer}!"),
        false => prefer.to_owned(),
    };
    let message = format!("Use `{prefer}` instead of `{current}`.");
    cx.offense_with_fix(selector, message, |fixer, cx| {
        match call_with_text(node, string, &prefer, text, cx) {
            Some(code) => fixer.replace(node, code),
            None => cx.hand_over(NO_TEXT),
        }
    });
}
