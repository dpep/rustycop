//! Adapted from RuboCop's `layout/empty_line_after_magic_comment.rb` (MIT, Copyright (c)
//! Bozhidar Batsov).

use crate::cops::support::lines::character_at;
use crate::cops::support::magic_comment::MagicComment;
use crate::cops::support::source_lines::{code_line, is_blank};
use crate::plugin::{Comment, ConfigError, Cop, CopDef, Cx, Interests, Value};

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/EmptyLineAfterMagicComment", |config| {
        let lines = match config.get("NumberOfEmptyLines") {
            None => 1,
            Some(Value::Int(lines)) if *lines > 0 => *lines as usize,
            Some(other) => {
                let message = format!(
                    "The `Layout/EmptyLineAfterMagicComment` cop only accepts a positive \
                     integer for its `NumberOfEmptyLines` configuration parameter, but \
                     `{}` was given.",
                    other.inspect()
                );
                return Err(ConfigError(message));
            }
        };
        Ok(EmptyLineAfterMagicComment { lines })
    })
}

struct EmptyLineAfterMagicComment {
    lines: usize,
}

impl Cop for EmptyLineAfterMagicComment {
    fn interests(&self) -> Interests {
        Interests::new()
    }

    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        let Some(comment) = last_magic_comment(cx) else {
            return;
        };
        let after = || (comment.line + 1..).map(|line| code_line(cx, line));
        let found = after()
            .take_while(|line| line.is_some_and(is_blank))
            .count();
        if found >= self.lines || after().nth(found).flatten().is_none() {
            return;
        }
        let at = character_at(cx, cx.source().line_span(comment.line + 1).start);
        let message = format!(
            "Expected at least {} empty line{} after magic comments; found {found}.",
            self.lines,
            if self.lines == 1 { "" } else { "s" },
        );
        cx.offense_with_fix(at, message, |fixer, _| {
            fixer.insert_before(at, "\n".repeat(self.lines - found));
        });
    }
}

fn last_magic_comment<'a>(cx: &Cx<'a>) -> Option<&'a Comment> {
    let comments = cx.comments();
    let before_code = match cx.root() {
        // A comment on the first line of code is not above it.
        Some(root) => match comments.first() {
            Some(first) if first.span.start < root.span().start => {
                let code = root.first_line();
                &comments[..comments.partition_point(|comment| comment.line < code)]
            }
            _ => &[],
        },
        None => comments,
    };
    let mut from_last = before_code.iter().rev();
    from_last.find(|comment| MagicComment::parse(cx.text(**comment)).is_any())
}
