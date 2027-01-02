//! Adapted from rubocop-performance's `performance/start_with.rb` (MIT, Copyright (c) 2012-26 Bozhidar Batsov).

use crate::cops::support::regexp_metacharacter::{Anchors, NO_TEXT, call_with_text, matched};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

const MESSAGE: &str =
    "Use `String#start_with?` instead of a regex match anchored to the beginning of the string.";

pub(crate) fn def() -> CopDef {
    CopDef::new("Performance/StartWith", |config| {
        Ok(StartWith {
            anchors: Anchors::new(config),
        })
    })
}

struct StartWith {
    anchors: Anchors,
}

impl Cop for StartWith {
    fn interests(&self) -> Interests {
        Interests::new()
            .calls(&["match", "=~", "match?"])
            .kinds(&[Kind::MatchWithLvasgn])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some((string, text)) = matched(node, |it| self.anchors.text_at_start(it)) else {
            return;
        };
        cx.offense_with_fix(node, MESSAGE, |fixer, cx| {
            match call_with_text(node, string, "start_with?", text, cx) {
                Some(code) => fixer.replace(node, code),
                None => cx.hand_over(NO_TEXT),
            }
        });
    }
}
