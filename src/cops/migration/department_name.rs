//! Adapted from RuboCop's `migration/department_name.rb` (MIT, Copyright (c) Bozhidar
//! Batsov).

use crate::cops::support::util::is_space;
use crate::plugin::{Cop, CopDef, Cx, Interests, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Migration/DepartmentName", |_| Ok(DepartmentName))
}

struct DepartmentName;

impl Cop for DepartmentName {
    fn interests(&self) -> Interests {
        Interests::new().directives()
    }

    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        for comment in cx.comments() {
            let text = cx.text(*comment);
            let Some(names) = names(text) else { continue };
            let mut start = comment.span.end - names.len() as u32;
            for name in each_name(names) {
                if !check(name, start, cx) || !name.chars().all(may_be_in_name) {
                    break;
                }
                start += name.len() as u32;
            }
        }
    }
}

/// What comes after `# rubocop:disable` and the like.
fn names(comment: &str) -> Option<&str> {
    let skip = |text: &'_ str| text.len() - text.trim_start_matches(' ').len();
    let after = |text: &str, word: &str| {
        let start = skip(text);
        text[start..]
            .starts_with(word)
            .then_some(start + word.len())
    };
    let mut at = after(comment, "#").filter(|_| comment.starts_with('#'))?;
    at += after(&comment[at..], "rubocop")?;
    at += after(&comment[at..], ":")?;
    let mut modes = ["disable", "enable", "todo"].into_iter();
    at += modes.find_map(|mode| after(&comment[at..], mode))?;
    let spaces = skip(&comment[at..]);
    (spaces > 0).then(|| &comment[at + spaces..])
}

/// The names, and between them the commas with the space around them.
fn each_name(names: &str) -> impl Iterator<Item = &str> {
    let mut rest = names;
    std::iter::from_fn(move || {
        let is_word = |c: char| c.is_ascii_alphanumeric() || c == '_';
        let end = match rest.starts_with(',') {
            true => rest.find(is_word),
            false => rest.find(','),
        };
        let (name, after) = rest.split_at(end.unwrap_or(rest.len()));
        rest = after;
        (!name.is_empty()).then_some(name)
    })
}

fn may_be_in_name(c: char) -> bool {
    c.is_ascii_alphabetic() || matches!(c, '/' | ',' | ' ')
}

/// Reports a cop that lacks its department. `false` if that is left to RuboCop.
fn check(written: &str, start: u32, cx: &mut Cx<'_>) -> bool {
    let name = written.trim_matches(|c| is_space(c) || c == '\0');
    let is_word = name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    let directives = cx.directives();
    if !is_word || name.contains("all") || directives.is_department(name) {
        return true;
    }
    // With a tab before the name, it is this that RuboCop looks up.
    let looked_up = &written[..name.len()];
    let qualified = directives.qualify(looked_up, false);
    let Some(qualified) = qualified.filter(|_| !directives.may_lack_cops()) else {
        cx.hand_over("only RuboCop knows every cop of that name");
        return false;
    };
    let qualified = match qualified.contains('/') {
        true => Some(qualified),
        false => directives.legacy_name(looked_up).map(str::to_owned),
    };
    let at = Span::new(start, start + name.len() as u32);
    cx.offense_with_fix(at, "Department name is missing.", |fixer, _| {
        if let Some(qualified) = qualified {
            fixer.replace(at, qualified);
        }
    });
    true
}
