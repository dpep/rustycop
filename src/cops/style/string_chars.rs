//! Adapted from RuboCop's `style/string_chars.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::util::only;
use crate::plugin::{Cop, CopDef, Cx, Interests, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/StringChars", |_| Ok(StringChars))
}

struct StringChars;

impl Cop for StringChars {
    fn interests(&self) -> Interests {
        Interests::new().calls(&["split"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let separator = only(node.arguments()).map(Node::source);
        if !matches!(separator, Some("//" | "''" | "\"\"")) {
            return;
        }
        if let Some(name) = node.selector() {
            let at = name.to(node.span());
            let message = format!("Use `chars` instead of `{}`.", cx.text(at));
            cx.offense_with_fix(at, message, |fixer, _| fixer.replace(at, "chars"));
        }
    }
}
