//! Adapted from RuboCop's `style/comment_annotation.rb` and `mixin/annotation_comment.rb`
//! (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::source_lines::looks_like_comment;
use crate::plugin::{Comment, ConfigError, Cop, CopDef, Cx, Interests, RubyRegex, Span, Value};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/CommentAnnotation", |config| {
        let keywords = config.get("Keywords").and_then(Value::as_list);
        let keywords = keywords.ok_or_else(|| ConfigError("Keywords is not a list".into()))?;
        let keywords = keywords.iter().map(|keyword| keyword.as_str());
        let keywords: Option<Vec<&str>> = keywords.collect();
        let mut keywords =
            keywords.ok_or_else(|| ConfigError("Keywords has more than strings".into()))?;
        keywords.sort_by_key(|keyword| std::cmp::Reverse(keyword.chars().count()));
        let escaped: Vec<String> = keywords
            .iter()
            .map(|keyword| RubyRegex::escape(keyword))
            .collect();
        // `Regexp.union` of nothing matches nothing.
        let any = match escaped.is_empty() {
            true => "(?!)".into(),
            false => escaped.join("|"),
        };
        let pattern = format!(r"/^(# ?)(\b(?i-mx:{any})\b)(\s*:)?(\s+)?(\S+)?/i");
        Ok(CommentAnnotation {
            pattern: RubyRegex::from_literal(&pattern).map_err(ConfigError)?,
            keywords: keywords.into_iter().map(str::to_lowercase).collect(),
            has_colon: config.get("RequireColon").is_some_and(Value::is_truthy),
        })
    })
}

struct CommentAnnotation {
    pattern: RubyRegex,
    /// In lower case.
    keywords: Vec<String>,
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
            if self.may_match(cx.text(comment))
                && (is_first || !looks_like_comment(cx.line_text(comment.line)))
            {
                self.check(comment, cx);
            }
        }
    }
}

impl CommentAnnotation {
    /// Cheaper than the pattern, and true for all that it matches.
    fn may_match(&self, text: &str) -> bool {
        let Some(rest) = text.strip_prefix('#') else {
            return true;
        };
        let rest = rest.strip_prefix(' ').unwrap_or(rest).as_bytes();
        let starts = |keyword: &String| {
            let start = rest.get(..keyword.len());
            start.is_some_and(|start| start.eq_ignore_ascii_case(keyword.as_bytes()))
        };
        !text.is_ascii() || self.keywords.iter().any(starts)
    }

    fn check(&self, comment: Comment, cx: &mut Cx<'_>) {
        let text = cx.text(comment);
        let Some(groups) = self.pattern.captures(text) else {
            return;
        };
        let group = |n: usize| groups[n].map(|(start, end)| &text[start..end]);
        let (Some((start, mut end)), colon, space) = (groups[2], group(3), group(4)) else {
            return;
        };
        let (keyword, has_note) = (&text[start..end], groups[5].is_some());
        let is_upper = keyword == keyword.to_uppercase();
        let is_just_a_word = is_capitalized(keyword) && colon.is_none() && has_note;
        let is_right = space.is_some() && has_note && is_upper && colon.is_some() == self.has_colon;
        if colon.or(space).is_none() || is_just_a_word || is_right {
            return;
        }
        for part in [3, 4] {
            end = groups[part].map_or(end, |(_, end)| end);
        }
        // RuboCop counts from the start of the comment, wherever the line is.
        let margin = groups[1].map_or(0, |(start, _)| start);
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

/// `keyword == keyword.capitalize`
fn is_capitalized(keyword: &str) -> bool {
    let mut chars = keyword.chars();
    let Some(first) = chars.next() else {
        return true;
    };
    let rest = chars.as_str();
    first.to_uppercase().eq([first]) && rest.to_lowercase() == rest
}
