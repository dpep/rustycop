//! Adapted from RuboCop's `style/file_touch.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::file_open::file_open;
use crate::cops::support::util::only;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/FileTouch", |_| Ok(FileTouch))
}

struct FileTouch;

impl Cop for FileTouch {
    fn interests(&self) -> Interests {
        Interests::new().consts(&["File"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(open) = file_open(node) else {
            return;
        };
        let mut arguments = open.arguments();
        let (Some(path), Some(mode)) = (arguments.next(), only(arguments)) else {
            return;
        };
        let modes = ["a", "a+", "ab", "a+b", "at", "a+t"];
        let appends = mode.str_value().is_some_and(|mode| modes.contains(&mode));
        let is_empty = |block: &Node<'_>| block.kind() == Kind::Block && block.body().is_none();
        let Some(block) = open.block_node().filter(|it| appends && is_empty(it)) else {
            return;
        };
        let touch = format!("FileUtils.touch({})", path.source());
        let message =
            format!("Use `{touch}` instead of `File.open` in append mode with empty block.");
        cx.offense_with_fix(block, message, |fixer, _| fixer.replace(block, touch));
    }
}
