//! Adapted from RuboCop's `style/block_comments.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::range_help::offset_by;
use crate::plugin::{Cop, CopDef, Cx, Interests, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/BlockComments", |config| {
        let uses_parser_gem = config.target_ruby() < (3, 3);
        Ok(BlockComments { uses_parser_gem })
    })
}

struct BlockComments {
    uses_parser_gem: bool,
}

impl Cop for BlockComments {
    fn interests(&self) -> Interests {
        Interests::new()
    }

    fn on_start(&self, cx: &mut Cx<'_>) {
        for comment in cx.comments() {
            let span = comment.span;
            if !cx.text(span).starts_with("=begin") {
                continue;
            }
            let begin = Span::new(span.start, span.start + "=begin\n".len() as u32);
            let has_newline = cx.text(span).ends_with('\n');
            // At the end of a file with no newline, RuboCop leaves the last two letters.
            let (start, end) = if has_newline { (-5, 0) } else { (-6, -2) };
            let (start, end) = (offset_by(cx, span.end, start), offset_by(cx, span.end, end));
            if !has_newline && (self.uses_parser_gem || start < begin.end) {
                cx.hand_over("RuboCop fails on a `=end` that ends the file, or ends it later");
                return;
            }
            let end = Span::new(start, end);
            cx.offense_with_fix(span, "Do not use block comments.", |fixer, cx| {
                fixer.remove(begin);
                let contents = Span::new(begin.end, end.start);
                if !contents.is_empty() {
                    fixer.replace(contents, as_line_comments(cx.text(contents)));
                }
                fixer.remove(end);
            });
        }
    }
}

fn as_line_comments(text: &str) -> String {
    let text = format!("# {text}").replace("\n\n", "\n#\n");
    let mut lines = text.split('\n').peekable();
    let mut commented = lines.next().unwrap_or_default().to_owned();
    while let Some(line) = lines.next() {
        let is_code = !line.starts_with('#') && (!line.is_empty() || lines.peek().is_some());
        commented.push_str(if is_code { "\n# " } else { "\n" });
        commented.push_str(line);
    }
    commented
}
