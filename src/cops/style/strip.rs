//! Adapted from RuboCop's `style/strip.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Node, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/Strip", |_config| Ok(Strip))
}

struct Strip;

impl Cop for Strip {
    fn interests(&self) -> Interests {
        Interests::new().calls(&["lstrip", "rstrip"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let other = match node.method_name() {
            Some("lstrip") => "rstrip",
            _ => "lstrip",
        };
        let first = node.receiver().filter(|first| {
            first.kind().is_call() && first.is_method(other) && !first.has_arguments()
        });
        let Some(selector) = first
            .and_then(Node::selector)
            .filter(|_| !node.has_arguments())
        else {
            return;
        };
        let at = Span::new(selector.start, node.span().end);
        let message = format!("Use `strip` instead of `{}`.", cx.text(at));
        cx.offense_with_fix(at, message, |fixer, _| fixer.replace(at, "strip"));
    }
}
