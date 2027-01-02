//! Adapted from rubocop-performance's `performance/end_with.rb` (MIT, Copyright (c) 2012-26 Bozhidar Batsov).

use crate::cops::support::regexp_metacharacter::{Anchors, NO_TEXT, call_with_text, matched};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

const MESSAGE: &str =
    "Use `String#end_with?` instead of a regex match anchored to the end of the string.";

pub(crate) fn def() -> CopDef {
    CopDef::new("Performance/EndWith", |config| {
        Ok(EndWith {
            anchors: Anchors::new(config),
        })
    })
}

struct EndWith {
    anchors: Anchors,
}

impl Cop for EndWith {
    fn interests(&self) -> Interests {
        Interests::new()
            .calls(&["match", "=~", "match?"])
            .kinds(&[Kind::MatchWithLvasgn])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some((string, text)) = matched(node, |it| self.anchors.text_at_end(it)) else {
            let receiver = node.receiver().filter(|_| node.kind() == Kind::Send);
            if !node.has_arguments()
                && receiver.is_some_and(|it| self.anchors.text_at_end(it).is_some())
            {
                cx.hand_over("RuboCop fails on a `match` without an argument");
            }
            return;
        };
        cx.offense_with_fix(node, MESSAGE, |fixer, cx| {
            match call_with_text(node, string, "end_with?", text, cx) {
                Some(code) => fixer.replace(node, code),
                None => cx.hand_over(NO_TEXT),
            }
        });
    }
}
