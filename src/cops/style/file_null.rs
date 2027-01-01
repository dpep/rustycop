//! Adapted from RuboCop's `style/file_null.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/FileNull", |_| Ok(FileNull))
}

struct FileNull;

impl Cop for FileNull {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Str])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(path) = node.str_value().filter(|path| is_null_device(path)) else {
            return;
        };
        let is_part =
            |parent: Node<'_>| matches!(parent.kind(), Kind::Array | Kind::Pair | Kind::Dstr);
        if node.parent().is_some_and(is_part) {
            return;
        }
        // `NUL` alone may mean something else, unless the file deals with the other one.
        let has_dev_null = || {
            let mut nodes = cx.root().into_iter().flat_map(Node::descendants);
            nodes.any(|node| node.str_value().is_some_and(is_dev_null))
        };
        if path.eq_ignore_ascii_case("nul") && !has_dev_null() {
            return;
        }
        let message = format!("Use `File::NULL` instead of `{path}`.");
        cx.offense_with_fix(node, message, |fixer, _| fixer.replace(node, "File::NULL"));
    }
}

fn is_dev_null(path: &str) -> bool {
    path.eq_ignore_ascii_case("/dev/null")
}

fn is_null_device(path: &str) -> bool {
    match path.len() {
        3 | 4 => path.eq_ignore_ascii_case("nul") || path.eq_ignore_ascii_case("nul:"),
        9 => is_dev_null(path),
        _ => false,
    }
}
