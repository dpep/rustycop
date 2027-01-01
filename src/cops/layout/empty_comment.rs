use crate::cops::support::range_help::{
    Space, by_whole_lines_with_newline, with_surrounding_space,
};
use crate::cops::support::util::is_space;
use crate::plugin::{Comment, Cop, CopDef, Cx, Interests, Value};

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/EmptyComment", |config| {
        let is_on = |option| config.get(option).is_some_and(Value::is_truthy);
        Ok(EmptyComment {
            allows_borders: is_on("AllowBorderComment"),
            allows_margins: is_on("AllowMarginComment"),
        })
    })
}

struct EmptyComment {
    /// `########`
    allows_borders: bool,
    /// An empty line of a comment with text.
    allows_margins: bool,
}

impl Cop for EmptyComment {
    fn interests(&self) -> Interests {
        Interests::new()
    }

    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        let comments = cx.comments();
        let Some(first) = comments.iter().position(|c| self.is_empty(c, cx)) else {
            return;
        };
        if !self.allows_margins {
            for comment in &comments[first..] {
                if self.is_empty(comment, cx) {
                    report(comment, cx);
                }
            }
            return;
        }
        let is_next = |a: &Comment, b: &Comment| {
            a.line + 1 == b.line && cx.column(a.span.start) == cx.column(b.span.start)
        };
        let blocks: Vec<&[Comment]> = comments.chunk_by(is_next).collect();
        for block in blocks {
            if block.iter().all(|comment| self.is_empty(comment, cx)) {
                block.iter().for_each(|comment| report(comment, cx));
            }
        }
    }
}

impl EmptyComment {
    fn is_empty(&self, comment: &Comment, cx: &Cx<'_>) -> bool {
        let text = cx
            .text(*comment)
            .trim_end_matches(|c| is_space(c) || c == '\0');
        text == "#" || !self.allows_borders && text.bytes().all(|byte| byte == b'#')
    }
}

fn report(comment: &Comment, cx: &mut Cx<'_>) {
    cx.offense_with_fix(*comment, "Source code comment is empty.", |fixer, cx| {
        let space = Space {
            newlines: false,
            ..Space::default()
        };
        fixer.remove(if comment.own_line {
            by_whole_lines_with_newline(cx, *comment)
        } else {
            with_surrounding_space(cx, *comment, space)
        });
    });
}
