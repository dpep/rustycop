//! Adapted from RuboCop's `security/io_methods.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::util::{is_space, sent_to};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Security/IoMethods", |_| Ok(IoMethods))
}

struct IoMethods;

impl Cop for IoMethods {
    fn interests(&self) -> Interests {
        Interests::new().consts(&["IO"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(call) = sent_to(node).filter(|_| node.source() == "IO") else {
            return;
        };
        let Some(method @ ("read" | "binread" | "write" | "binwrite" | "foreach" | "readlines")) =
            call.method_name()
        else {
            return;
        };
        let path = call.first_argument().filter(|it| it.kind() == Kind::Str);
        if let Some(path) = path {
            let Some(text) = path.str_value() else {
                return cx.hand_over("a path that isn't valid text");
            };
            // This runs a program.
            if text
                .trim_start_matches(|c| is_space(c) || c == '\0')
                .starts_with('|')
            {
                return;
            }
        }
        let message = format!("`File.{method}` is safer than `IO.{method}`.");
        cx.offense_with_fix(call, message, |fixer, _| fixer.replace(node, "File"));
    }
}
