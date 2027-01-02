//! Adapted from rubocop-performance's `performance/string_include.rb` (MIT, Copyright (c) 2012-26 Bozhidar Batsov).

use crate::cops::support::regexp_metacharacter::{
    NO_TEXT, call_with_text, is_literal, matched, only_text,
};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Performance/StringInclude", |_| Ok(StringInclude))
}

struct StringInclude;

impl Cop for StringInclude {
    fn interests(&self) -> Interests {
        Interests::new()
            .calls(&["match", "=~", "!~", "match?", "==="])
            .kinds(&[Kind::MatchWithLvasgn])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let text_of = |it| only_text(it).filter(|text| is_literal(text));
        let Some((string, text)) = matched(node, text_of) else {
            return;
        };
        let is_negated = node.kind() == Kind::Send && node.is_method("!~");
        let bang = if is_negated { "!" } else { "" };
        let message = format!(
            "Use `{bang}String#include?` instead of a regex match with literal-only pattern."
        );
        cx.offense_with_fix(node, message, |fixer, cx| {
            match call_with_text(node, string, "include?", text, cx) {
                Some(code) => fixer.replace(node, format!("{bang}{code}")),
                None => cx.hand_over(NO_TEXT),
            }
        });
    }
}
