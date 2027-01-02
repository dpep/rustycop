//! Adapted from RuboCop's `style/file_open.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::file_open::file_open;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/FileOpen", |_| Ok(FileOpen))
}

struct FileOpen;

impl Cop for FileOpen {
    fn interests(&self) -> Interests {
        Interests::new().consts(&["File"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(open) = file_open(node).filter(|it| !it.has_block_argument()) else {
            return;
        };
        let leaks = |parent: Node<'_>| {
            let receiver = || parent.receiver().is_some_and(|it| it.same_code(open));
            parent.kind() == Kind::Lvasgn || receiver()
        };
        if !open.is_value_used() || open.parent().is_some_and(leaks) {
            let message =
                "`File.open` without a block may leak a file descriptor; use the block form.";
            cx.offense(open, message);
        }
    }
}
