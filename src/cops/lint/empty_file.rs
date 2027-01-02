//! Adapted from RuboCop's `lint/empty_file.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::source_lines::{is_blank, looks_like_comment};
use crate::plugin::{Cop, CopDef, Cx, Interests};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/EmptyFile", |config| {
        let allows_comments = config.is_on("AllowComments");
        Ok(EmptyFile { allows_comments })
    })
}

struct EmptyFile {
    allows_comments: bool,
}

impl Cop for EmptyFile {
    fn interests(&self) -> Interests {
        Interests::new()
    }

    fn on_start(&self, cx: &mut Cx<'_>) {
        let is_empty = cx.source().text().is_empty();
        let is_code = |line: &str| !is_blank(line) && !looks_like_comment(line);
        let has_code = || {
            cx.source()
                .code_lines()
                .any(|(_, line)| is_code(cx.text(line)))
        };
        if is_empty || !self.allows_comments && !has_code() {
            cx.global_offense("Empty file detected.");
        }
    }
}
