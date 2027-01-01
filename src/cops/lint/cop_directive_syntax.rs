//! Adapted from RuboCop's `lint/cop_directive_syntax.rb` (MIT, Copyright (c) Bozhidar
//! Batsov).

use crate::cops::support::name_similarity::{find_similar_name, levenshtein};
use crate::cops::support::util::is_space;
use crate::plugin::{
    Comment, Cop, CopDef, Cx, Directive, FileDirectives, Interests, Mode, RubyRegex,
    WrittenDirective,
};
use std::borrow::Cow;
use std::sync::LazyLock;

const MALFORMED: &str = "Malformed directive comment detected.";
const NO_MODE: &str = "The mode name is missing.";
const BAD_MODE: &str = "The mode name must be one of `enable`, `disable`, `disable-next`, \
                        `enable-next`, `todo`, `todo-next`, `next`, `push`, or `pop`.";
const NO_COP: &str = "The cop name is missing.";
const SEVERAL: &str = "Only the first directive on a line takes effect. \
                       List the cop names in a single directive instead.";
const BAD_COPS: &str = "Cop names must be separated by commas. \
                        Comment in the directive must start with `--`.";
const BAD_SIGNED: &str = "`push` and `next` arguments must be `+`- or `-`-prefixed \
                          cop names, and `pop` takes no arguments.";
const NEXT_AFTER_CODE: &str = "A `-next` directive must be on its own line, above the \
                               statement it applies to.";

const MODES: [&str; 9] = [
    "disable",
    "enable",
    "todo",
    "push",
    "pop",
    "disable-next",
    "todo-next",
    "enable-next",
    "next",
];

/// What looks like a directive with another keyword.
static NEAR_MISS: LazyLock<RubyRegex> = LazyLock::new(|| {
    let mut modes = MODES;
    modes.sort_by_key(|mode| std::cmp::Reverse(mode.len()));
    let modes = modes.join("|");
    RubyRegex::new(&format!(r"\A#+\s*([A-Za-z][\w-]*)\s*:\s*(?:{modes})\b"))
        .expect("the pattern is fixed")
});

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/CopDirectiveSyntax", |_| Ok(CopDirectiveSyntax))
}

struct CopDirectiveSyntax;

impl Cop for CopDirectiveSyntax {
    fn interests(&self) -> Interests {
        Interests::new().directives()
    }

    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        let directives = cx.directives();
        for comment in cx.comments() {
            let text = cx.text(*comment);
            let Some((keyword, after)) = keyword(text) else {
                continue;
            };
            if keyword == "rubocop" && !text.starts_with("##") {
                let found: Vec<_> = WrittenDirective::each(text).collect();
                let directive = || directives.iter().find(|d| d.comment == *comment);
                check(comment, text, after, &found, directive, cx);
            } else if is_near_miss(keyword, text) {
                let message = format!(
                    "{MALFORMED} The directive keyword must be `rubocop`, not `{keyword}`."
                );
                cx.offense(*comment, message);
            }
        }
    }
}

fn check<'a>(
    comment: &Comment,
    text: &'a str,
    after_marker: &str,
    found: &[WrittenDirective<'a>],
    directive: impl Fn() -> Option<&'a Directive>,
    cx: &mut Cx<'a>,
) {
    let several = several(text, found);
    if several.len() > 1 {
        cx.offense_with_fix(*comment, format!("{MALFORMED} {SEVERAL}"), |fixer, _| {
            if let Some(merged) = merged(text, &several) {
                fixer.replace(*comment, merged);
            }
        });
        return;
    }
    if let Some(problem) = problem(text, after_marker, found.first()) {
        cx.offense(*comment, format!("{MALFORMED} {problem}"));
        return;
    }
    let Some(directive) = directive() else { return };
    let is_for_next = matches!(
        directive.mode,
        Mode::DisableNext | Mode::EnableNext | Mode::Next
    );
    if is_for_next && !comment.own_line {
        cx.offense(*comment, NEXT_AFTER_CODE);
    } else if let Some(name) = unknown_cop(directive, &cx.directives()) {
        if cx.directives().may_lack_cops() {
            cx.hand_over("the cop may be one that only Ruby knows");
            return;
        }
        let names: Vec<&str> = cx.directives().cop_names().collect();
        let suggestion = match find_similar_name(name, &names) {
            Some(similar) => Cow::from(format!(" (did you mean `{similar}`?)")),
            None => "".into(),
        };
        cx.offense(*comment, format!("Unknown cop name `{name}`{suggestion}."));
    }
}

/// The word before a colon that a comment starts with, and what follows them. Few comments
/// have one.
fn keyword(text: &str) -> Option<(&str, &str)> {
    let bytes = text.as_bytes();
    let skip = |from: usize, skipped: fn(u8) -> bool| {
        let rest = bytes[from..].iter();
        from + rest.take_while(|byte| skipped(**byte)).count()
    };
    let start = skip(skip(0, |b| b == b'#'), |b| is_space(b.into()));
    let end = skip(start, |b| b.is_ascii_alphanumeric() || b"_-".contains(&b));
    let colon = skip(end, |b| is_space(b.into()));
    (bytes.get(colon) == Some(&b':')).then(|| (&text[start..end], &text[colon + 1..]))
}

/// Whether a word is close to the right one, and the comment would be a directive with it.
fn is_near_miss(word: &str, text: &str) -> bool {
    word.len().abs_diff("rubocop".len()) <= 2
        && word != "rubocop"
        && NEAR_MISS.is_match(text)
        && levenshtein(&word.to_lowercase(), "rubocop") <= 2
}

/// Every directive in the comment, except for those that its reason mentions.
fn several<'a>(text: &str, found: &[WrittenDirective<'a>]) -> Vec<WrittenDirective<'a>> {
    let is_last = |directive: &WrittenDirective<'_>| {
        let rest = &text[directive.at.1..];
        rest.trim_matches(is_space).is_empty()
    };
    let has_reason = found.first().is_some_and(|first| {
        let reason = text[first.at.1..].trim_start().strip_prefix("--");
        reason.is_some_and(|reason| !reason.trim().is_empty())
    });
    let counted = found.iter().enumerate();
    let counted = counted.filter(|(i, directive)| *i == 0 || !has_reason || is_last(directive));
    counted.map(|(_, directive)| *directive).collect()
}

/// One directive that says what all of them do. `None` if there is other text between
/// them, or no such directive.
fn merged(text: &str, found: &[WrittenDirective<'_>]) -> Option<String> {
    let next = found[1..].iter().map(|directive| directive.at.0);
    let gaps = found.iter().zip(next.chain([text.len()]));
    let mut gaps = gaps.map(|(directive, next)| &text[directive.at.1..next]);
    if gaps.any(|gap| !gap.trim().is_empty()) {
        return None;
    }
    let word = found[0].word;
    let all_disable = || found.iter().all(|d| matches!(d.word, "disable" | "todo"));
    if found.iter().any(|directive| directive.word != word) && !all_disable() {
        return None;
    }
    let mut cops: Vec<&str> = Vec::new();
    for cop in found.iter().flat_map(|d| d.cops.unwrap_or("").split(',')) {
        let cop = cop.trim();
        if !cop.is_empty() && !cops.contains(&cop) {
            cops.push(cop);
        }
    }
    let can_merge = !cops.is_empty() && !cops.contains(&"all");
    can_merge.then(|| format!("# rubocop:{word} {}", cops.join(", ")))
}

fn problem(
    text: &str,
    after_marker: &str,
    found: Option<&WrittenDirective<'_>>,
) -> Option<&'static str> {
    let lacks_cops = found.is_some_and(|found| {
        let takes_cops = !matches!(found.mode(), Mode::Push | Mode::Pop);
        let ends = text[found.at.1..].trim_matches(is_space).is_empty();
        takes_cops && found.at.0 == 0 && found.cops.is_none() && found.signed.is_none() && ends
    });
    let has_bad_cops = found.is_some_and(|found| match found.mode() {
        Mode::Pop => found.cops.is_some() || found.signed.is_some(),
        Mode::Push | Mode::Next => found.cops.is_some(),
        _ => false,
    });
    let has_other_text = || {
        let Some(found) = found else { return true };
        let rest = text[found.at.1..].trim_start();
        !rest.is_empty() && !rest.starts_with("--")
    };
    if !lacks_cops && !has_bad_cops && !has_other_text() {
        return None;
    }
    Some(match after_marker.split_ascii_whitespace().next() {
        None => NO_MODE,
        Some(mode) if !MODES.contains(&mode) => BAD_MODE,
        _ if lacks_cops => NO_COP,
        _ if has_bad_cops => BAD_SIGNED,
        _ => BAD_COPS,
    })
}

/// The first name that is neither a cop's nor a department's.
fn unknown_cop<'a>(directive: &'a Directive, known: &FileDirectives<'_>) -> Option<&'a str> {
    let names = match directive.mode {
        Mode::Pop => return None,
        _ if directive.is_for_all() => return None,
        Mode::Push | Mode::Next => {
            let names = directive.signed_names().into_iter();
            names.map(|(_, name)| name).collect()
        }
        _ => directive.raw_names(),
    };
    names.into_iter().find(|name| {
        !known.is_department(name)
            && known
                .qualify(name, true)
                .is_some_and(|name| !known.is_cop(&name))
    })
}
