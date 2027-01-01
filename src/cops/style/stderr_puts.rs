//! Adapted from RuboCop's `style/stderr_puts.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/StderrPuts", |_config| Ok(StderrPuts))
}

struct StderrPuts;

impl Cop for StderrPuts {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["puts"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let (Some(receiver), Some(selector)) = (node.receiver(), node.selector()) else {
            return;
        };
        let is_stderr = receiver.is_global_const("STDERR")
            || receiver.kind() == Kind::Gvar && receiver.name() == Some("$stderr");
        if !is_stderr || !node.has_arguments() {
            return;
        }
        let at = Span::new(node.span().start, selector.end);
        let current = receiver.source();
        let message =
            format!("Use `warn` instead of `{current}.puts` to allow such output to be disabled.");
        cx.offense_with_fix(at, message, |fixer, _| fixer.replace(at, "warn"));
    }
}
