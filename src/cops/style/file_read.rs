//! Adapted from RuboCop's `style/file_read.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::file_open::{called_on_opened, file_open, passes_method};
use crate::plugin::{Cop, CopDef, Cx, Interests, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/FileRead", |_| Ok(FileRead))
}

struct FileRead;

impl Cop for FileRead {
    fn interests(&self) -> Interests {
        Interests::new().consts(&["File"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some((open, (path, mode, reads))) =
            file_open(node).and_then(|it| Some((it, opened(it)?)))
        else {
            return;
        };
        let whole = match reads {
            true => Some(open),
            false => called_on_opened(open, "read")
                .filter(|(_, call)| !call.has_arguments())
                .map(|(whole, _)| whole),
        };
        let (Some(whole), Some(selector)) = (whole, open.selector()) else {
            return;
        };
        let read = match mode.ends_with('b') {
            true => "binread",
            false => "read",
        };
        cx.offense_with_fix(whole, format!("Use `File.{read}`."), |fixer, _| {
            let replacement = format!("{read}({})", path.source());
            fixer.replace(selector.to(whole.span()), replacement);
        });
    }
}

/// `file_open?`: the path, the mode, and whether there is a `&:read`
fn opened(open: Node<'_>) -> Option<(Node<'_>, &str, bool)> {
    let mut arguments = open.arguments();
    let path = arguments.next()?;
    let mut next = arguments.next();
    let modes = ["r", "rt", "rb", "r+", "r+t", "r+b"];
    let mode = next
        .and_then(Node::str_value)
        .filter(|mode| modes.contains(mode));
    if mode.is_some() {
        next = arguments.next();
    }
    let reads = next.is_some_and(|it| passes_method(it, "read"));
    (arguments.is_empty() && (reads || next.is_none())).then_some((
        path,
        mode.unwrap_or("r"),
        reads,
    ))
}
