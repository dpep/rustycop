//! Adapted from RuboCop's `style/nested_file_dirname.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/NestedFileDirname", |_| Ok(NestedFileDirname)).min_ruby(3, 1)
}

struct NestedFileDirname;

impl Cop for NestedFileDirname {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["dirname"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if node.parent().is_some_and(is_file_dirname) {
            return;
        }
        let (mut call, mut level) = (node, 1);
        while let Some(inner) = call.first_argument().filter(|it| is_file_dirname(*it)) {
            (call, level) = (inner, level + 1);
        }
        let Some(selector) = node.selector().filter(|_| level > 1) else {
            return;
        };
        let Some(path) = call.first_argument() else {
            return cx.hand_over("`File.dirname` without a path");
        };
        let replacement = format!("dirname({}, {level})", path.source());
        let at = selector.to(node.span());
        cx.offense_with_fix(at, format!("Use `{replacement}` instead."), |fixer, _| {
            fixer.replace(at, replacement);
        });
    }
}

fn is_file_dirname(node: Node<'_>) -> bool {
    node.kind() == Kind::Send
        && node.is_method("dirname")
        && node.receiver().is_some_and(|it| it.is_global_const("File"))
}
