//! Adapted from RuboCop's `style/comment_annotation.rb` and `mixin/annotation_comment.rb`
//! (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::annotation_comment::Annotations;
use crate::cops::support::source_lines::looks_like_comment;
use crate::plugin::{Comment, Cop, CopDef, Cx, Interests, Span, Value};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/CommentAnnotation", |config| {
        Ok(CommentAnnotation {
            annotations: Annotations::new(config)?,
            has_colon: config.get("RequireColon").is_some_and(Value::is_truthy),
        })
    })
}

struct CommentAnnotation {
    annotations: Annotations,
    has_colon: bool,
}

impl Cop for CommentAnnotation {
    fn interests(&self) -> Interests {
        Interests::new()
    }

    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        let mut line_before = None;
        for &comment in cx.comments() {
            let is_first = line_before.is_none_or(|before| before + 1 < comment.line);
            line_before = Some(comment.line);
            if let Some(parts) = self.annotations.parts(cx.text(comment))
                && (is_first || !looks_like_comment(cx.line_text(comment.line)))
            {
                self.check(comment, parts, cx);
            }
        }
    }
}

impl CommentAnnotation {
    fn check(&self, comment: Comment, parts: [Option<(usize, usize)>; 5], cx: &mut Cx<'_>) {
        let text = cx.text(comment);
        let [margin, Some((start, end)), colon, space, note] = parts else {
            return;
        };
        let (keyword, has_note) = (&text[start..end], note.is_some());
        let is_upper = keyword == keyword.to_uppercase();
        if space.is_some() && has_note && is_upper && colon.is_some() == self.has_colon {
            return;
        }
        let (_, end) = space.or(colon).unwrap_or((start, end));
        // RuboCop counts from the start of the comment, wherever the line is.
        let margin = margin.map_or(0, |(start, _)| start);
        let chars = |to: usize| text[margin..to].chars().count();
        let offset = |to: usize| {
            let mut places = text.char_indices().map(|(at, _)| at);
            comment.span.start + places.nth(chars(to)).unwrap_or(text.len()) as u32
        };
        let at = Span::new(offset(start), offset(end));
        let message = match (has_note, self.has_colon) {
            (false, _) => {
                format!("Annotation comment, with keyword `{keyword}`, is missing a note.")
            }
            (true, has_colon) => format!(
                "Annotation keywords like `{keyword}` should be all upper case, followed by a {} \
                 then a note describing the problem.",
                if has_colon {
                    "colon, and a space,"
                } else {
                    "space,"
                },
            ),
        };
        cx.offense_with_fix(at, message, |fixer, _| {
            if has_note {
                let colon = if self.has_colon { ":" } else { "" };
                fixer.replace(at, format!("{}{colon} ", keyword.to_uppercase()));
            }
        });
    }
}
