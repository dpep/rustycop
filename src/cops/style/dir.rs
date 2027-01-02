//! Adapted from RuboCop's `style/dir.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/Dir", |_config| Ok(Dir)).min_ruby(2, 0)
}

struct Dir;

impl Cop for Dir {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["expand_path", "dirname"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let inside = match node.method_name() {
            Some("expand_path") => "dirname",
            _ => "realpath",
        };
        let path = file_method(node).filter(|path| path.is_method(inside));
        let file = path.and_then(file_method);
        if file.is_some_and(|file| file.kind() == Kind::Str && file.source() == "__FILE__") {
            let message = "Use `__dir__` to get an absolute path to the current file's directory.";
            cx.offense_with_fix(node, message, |fixer, _| fixer.replace(node, "__dir__"));
        }
    }
}

/// The only argument of a method of `File`.
fn file_method(call: Node<'_>) -> Option<Node<'_>> {
    let is_file = call.receiver().is_some_and(|it| it.is_global_const("File"));
    call.first_argument()
        .filter(|_| call.kind() == Kind::Send && is_file && call.arguments().count() == 1)
}
