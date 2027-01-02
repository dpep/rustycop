//! Adapted from RuboCop's `style/document_dynamic_eval_definition.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::util::is_space;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, RubyRegex};
use std::sync::LazyLock;

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/DocumentDynamicEvalDefinition", |_| {
        Ok(DocumentDynamicEvalDefinition)
    })
}

struct DocumentDynamicEvalDefinition;

impl Cop for DocumentDynamicEvalDefinition {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["eval", "class_eval", "module_eval", "instance_eval"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let code = node.first_argument().filter(|it| it.kind() == Kind::Dstr);
        let (Some(code), Some(selector)) = (code, node.selector()) else {
            return;
        };
        let mut interpolations = code.children().filter(|it| it.kind() == Kind::Begin);
        let has_comment = |it: Node<'_>| COMMENT.is_match(cx.line_text(it.first_line()));
        if interpolations.clone().next().is_none()
            || interpolations.all(has_comment)
            || is_documented(node, code, cx)
        {
            return;
        }
        let message = "Add a comment block showing its appearance if interpolated.";
        cx.offense(selector, message);
    }
}

static BLOCK_COMMENT: LazyLock<RubyRegex> =
    LazyLock::new(|| RubyRegex::new(r"^\s*#(?!{)").expect("the pattern is fixed"));
static COMMENT: LazyLock<RubyRegex> =
    LazyLock::new(|| RubyRegex::new(r"\s*#(?!{).*").expect("the pattern is fixed"));

/// `comment_block_docs?`: whether a comment around or in the heredoc looks like its code
fn is_documented(call: Node<'_>, code: Node<'_>, cx: &Cx<'_>) -> bool {
    let Some(body) = code.loc(Part::HeredocBody) else {
        return false;
    };
    let lines = cx.line(body.start)..=cx.line(body.end);
    let mut comments = blocks(lines.map(|line| (line, cx.line_text(line))));
    let around = (call.first_line()..=call.last_line())
        .filter_map(|line| Some((line, cx.text(*cx.comment_on_line(line)?))));
    comments.extend(blocks(around));
    if comments.is_empty() {
        return false;
    }
    let parts = code.children().map(|part| match part.kind() {
        Kind::Begin => ".+".to_owned(),
        _ => pattern_of(part.source()),
    });
    let Ok(appearance) = RubyRegex::new(&parts.collect::<String>()) else {
        return false;
    };
    comments.iter().any(|it| appearance.is_match(it)) || appearance.is_match(&comments.concat())
}

/// The comments among these lines, without their `#`, those on lines in a row as one.
fn blocks<'a>(lines: impl Iterator<Item = (u32, &'a str)>) -> Vec<String> {
    let mut blocks: Vec<(u32, String)> = Vec::new();
    for (line, text) in lines {
        if !BLOCK_COMMENT.is_match(text) {
            continue;
        }
        let text = without(&BLOCK_COMMENT, text);
        match blocks.last_mut().filter(|(last, _)| last + 1 == line) {
            Some((last, block)) => {
                *last = line;
                block.push('\n');
                block.push_str(&text);
            }
            None => blocks.push((line, text)),
        }
    }
    blocks.into_iter().map(|(_, block)| block).collect()
}

fn without(pattern: &RubyRegex, text: &str) -> String {
    let (mut rest, mut from) = (String::new(), 0);
    while let Some((start, end)) = pattern.find_from(text, from) {
        rest.push_str(&text[from..start]);
        from = end;
    }
    rest.push_str(&text[from..]);
    rest
}

/// `source_to_regexp`: what a comment has for code without interpolations, where the
/// backslash before a `#` is optional
fn pattern_of(code: &str) -> String {
    let is_blank = |c| is_space(c) || c == '\0';
    if code.trim_matches(is_blank).is_empty() {
        return r"\s+".to_owned();
    }
    let code = without(&COMMENT, code);
    let code = code.trim_matches(is_blank);
    if code.is_empty() {
        return String::new();
    }
    let parts: Vec<String> = code.split("\\#").map(RubyRegex::escape).collect();
    format!(r"\s*{}", parts.join(r"\\?#"))
}
