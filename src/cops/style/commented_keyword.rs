//! Adapted from RuboCop's `style/commented_keyword.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::range_help::{self, Space};
use crate::cops::support::util::is_space;
use crate::plugin::{Cop, CopDef, Cx, Interests, RubyRegex, WrittenDirective};
use std::sync::LazyLock;

const KEYWORDS: [&str; 5] = ["begin", "class", "def", "end", "module"];

fn regex(pattern: &str) -> RubyRegex {
    RubyRegex::new(pattern).expect("the pattern is fixed")
}
static ALLOWED: LazyLock<RubyRegex> = LazyLock::new(|| regex(r"#\s*:(?:nodoc|yields):"));
static SUBCLASS: LazyLock<RubyRegex> =
    LazyLock::new(|| regex(r"\A\s*class\s+(\w|::)+\s*<\s*(\w|::)+"));
static TYPE_ARGUMENTS: LazyLock<RubyRegex> = LazyLock::new(|| regex(r"\A#\[.+\]"));
static STEEP: LazyLock<RubyRegex> = LazyLock::new(|| regex(r"#\ssteep:ignore(\s|\z)"));

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/CommentedKeyword", |_| Ok(CommentedKeyword))
}

struct CommentedKeyword;

impl Cop for CommentedKeyword {
    fn interests(&self) -> Interests {
        Interests::new()
    }

    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        for comment in cx.comments().iter().filter(|comment| !comment.own_line) {
            let (line, text) = (cx.line_text(comment.line), cx.text(*comment));
            let Some(keyword) = keyword(line) else {
                continue;
            };
            if is_type_annotation(keyword, line, text) || is_allowed(line, text) {
                continue;
            }
            let message =
                format!("Do not place comments on the same line as the `{keyword}` keyword.");
            cx.offense_with_fix(*comment, message, |fixer, cx| {
                let space = Space {
                    newlines: false,
                    ..Space::default()
                };
                fixer.remove(range_help::with_surrounding_space(cx, *comment, space));
                if keyword != "end" {
                    let line = cx.source().line_span(comment.line);
                    fixer.insert_before(line, format!("{text}\n"));
                }
            });
        }
    }
}

/// The keyword that the line starts with, if a space follows.
fn keyword(line: &str) -> Option<&'static str> {
    let code = line.trim_start_matches(is_space);
    KEYWORDS.into_iter().find(|keyword| {
        let after = code.strip_prefix(keyword);
        after.is_some_and(|after| after.starts_with(is_space))
    })
}

/// Of RBS, written after the code it is for.
fn is_type_annotation(keyword: &str, line: &str, comment: &str) -> bool {
    match keyword {
        "class" => SUBCLASS.is_match(line) && TYPE_ARGUMENTS.is_match(comment),
        "def" | "end" => comment.starts_with("#:"),
        _ => false,
    }
}

fn is_allowed(line: &str, comment: &str) -> bool {
    STEEP.is_match(comment)
        || ALLOWED.is_match(line)
        || WrittenDirective::each(line).next().is_some()
}
