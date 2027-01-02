//! Adapted from rubocop-performance's `performance/string_replacement.rb` (MIT, Copyright (c) 2012-26 Bozhidar Batsov).

use crate::cops::support::range_help::from_selector;
use crate::cops::support::regexp_metacharacter::{NO_TEXT, is_literal, without_escapes};
use crate::cops::support::util::{only, to_string_literal};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Slot, Span};
use std::borrow::Cow;

pub(crate) fn def() -> CopDef {
    CopDef::new("Performance/StringReplacement", |_| Ok(StringReplacement))
}

struct StringReplacement;

impl Cop for StringReplacement {
    fn interests(&self) -> Interests {
        Interests::new().calls(&["gsub", "gsub!"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let mut arguments = node.arguments();
        let (Some(searched), Some(by), None) =
            (arguments.next(), arguments.next(), arguments.next())
        else {
            return;
        };
        let Some(text) = text_of(searched).filter(|_| by.kind() == Kind::Str) else {
            return;
        };
        let (Some(by), Some(text)) = (by.str_value(), text) else {
            return cx.hand_over(NO_TEXT);
        };
        if by.chars().nth(1).is_some() || text.chars().count() != 1 {
            return;
        }
        let (Some(at), Some(selector)) = (from_selector(node, node), node.selector()) else {
            return;
        };
        let bang = if node.is_method("gsub!") { "!" } else { "" };
        let prefer = format!("{}{bang}", if by.is_empty() { "delete" } else { "tr" });
        let message = format!("Use `{prefer}` instead of `gsub{bang}`.");
        cx.offense_with_fix(at, message, |fixer, cx| {
            fixer.replace(selector, prefer);
            if searched.kind() != Kind::Str {
                fixer.replace(searched, to_string_literal(&text));
            }
            if by.is_empty() {
                let end = node.loc(Part::End).map_or("", |end| cx.text(end));
                let rest = Span::new(searched.span().end, node.span().end);
                fixer.replace(rest, end);
            }
        });
    }
}

/// The text that is replaced, if that is always the same. `Some(None)` if it isn't UTF-8.
fn text_of(searched: Node<'_>) -> Option<Option<Cow<'_, str>>> {
    if searched.kind() == Kind::Str {
        return Some(searched.str_value().map(Cow::Borrowed));
    }
    let regexp = match searched.kind() {
        Kind::Send => constructed(searched)?,
        _ => searched,
    };
    let code = match regexp.kind() {
        Kind::Str => regexp.str_value(),
        Kind::Regexp => {
            let mut parts = regexp.children();
            let text = parts.next().filter(|it| it.kind() == Kind::Str)?;
            // An empty interpolation is passed over, as are no options.
            let after = parts.next().and_then(|it| it.slots().next());
            text.str_value()
                .filter(|_| matches!(after, None | Some(Slot::Nil)))
        }
        _ => None,
    };
    let code = code.filter(|code| is_literal(code))?;
    Some(without_escapes(code).map(Cow::Owned))
}

/// `a` of `Regexp.new(a)`
fn constructed(node: Node<'_>) -> Option<Node<'_>> {
    let is_regexp = |it: Node<'_>| it.kind() == Kind::Const && it.source() == "Regexp";
    let makes = node.is_method("new") || node.is_method("compile");
    only(node.arguments()).filter(|_| makes && node.receiver().is_some_and(is_regexp))
}
