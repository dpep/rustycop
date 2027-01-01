//! Adapted from RuboCop's `lint/redundant_cop_enable_directive.rb` and `CommentConfig`
//! (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::range_help::{Side, Space, with_surrounding_space};
use crate::cops::support::util::is_space;
use crate::plugin::{Cop, CopDef, Cx, Directive, FileDirectives, Fixer, Interests, Mode, Span};
use std::collections::HashMap;

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/RedundantCopEnableDirective", |_| {
        Ok(RedundantCopEnableDirective)
    })
}

struct RedundantCopEnableDirective;

impl Cop for RedundantCopEnableDirective {
    fn interests(&self) -> Interests {
        Interests::new().directives()
    }

    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        let directives = cx.directives();
        if cx.root().is_none() {
            return;
        }
        if directives.iter().any(|d| d.mode == Mode::Enable) {
            if directives.may_lack_cops() && directives.iter().any(|d| is_vague(d, &directives)) {
                return cx.hand_over("the directive may be for cops that only Ruby knows");
            }
            for (directive, names) in extra_enables(&directives) {
                report(directive, &names, cx);
            }
        }
        let mut depth = 0;
        for directive in directives.iter() {
            match directive.mode {
                Mode::Push => depth += 1,
                Mode::Pop if depth > 0 => depth -= 1,
                Mode::Pop => {
                    let message = "Unnecessary `rubocop:pop` without a matching `rubocop:push`.";
                    cx.offense_with_fix(at(directive), message, |fixer, cx| {
                        remove(directive, fixer, cx);
                    });
                }
                _ => {}
            }
        }
    }
}

/// Whether what it is for depends on cops that our registry may lack.
fn is_vague(directive: &Directive, known: &FileDirectives<'_>) -> bool {
    matches!(directive.mode, Mode::Enable | Mode::Disable)
        && (directive.is_for_all() || directive.raw_names().iter().any(|name| !known.is_cop(name)))
}

/// `extra_enabled_comments`: what each directive switches on that is on already.
fn extra_enables<'a>(directives: &FileDirectives<'a>) -> Vec<(&'a Directive, Vec<String>)> {
    let off = directives.disabled_cops();
    let mut off: HashMap<String, u32> = off.map(|cop| (cop.to_owned(), 1)).collect();
    let mut extra = Vec::new();
    for directive in directives.iter().filter(|d| d.comment.own_line) {
        match directive.mode {
            Mode::Disable => {
                for name in directives.cops_of(directive) {
                    *off.entry(name).or_default() += 1;
                }
            }
            Mode::Enable if directive.is_for_all() => {
                let mut is_extra = true;
                for times in off.values_mut().filter(|times| **times > 0) {
                    *times -= 1;
                    is_extra = false;
                }
                if is_extra {
                    extra.push((directive, vec!["all".to_owned()]));
                }
            }
            Mode::Enable => {
                let mut names = directives.cops_of(directive);
                names.retain(|name| match off.get_mut(name) {
                    Some(times @ 1..) => {
                        *times -= 1;
                        false
                    }
                    _ => true,
                });
                if !names.is_empty() {
                    extra.push((directive, names));
                }
            }
            _ => {}
        }
    }
    extra
}

fn report(directive: &Directive, names: &[String], cx: &mut Cx<'_>) {
    let comment = cx.text(directive.comment);
    let written = directive.raw_names();
    let directives = cx.directives();
    let departments = written.iter().filter(|name| directives.is_department(name));
    let departments: Vec<&str> = departments.copied().collect();
    for name in names {
        let is_from_department =
            departments.iter().any(|d| name.starts_with(d)) && !written.contains(&name.as_str());
        let name = match name.split_once('/') {
            Some((department, _)) if is_from_department => department,
            _ => name,
        };
        let Some(place) = place_of(name, comment) else {
            return cx.hand_over("the directive has no such name");
        };
        let start = directive.comment.span.start;
        let place = Span::new(start + place.start, start + place.end);
        let what = if name == "all" { "all cops" } else { name };
        cx.offense_with_fix(
            place,
            format!("Unnecessary enabling of {what}."),
            |fixer, cx| {
                if names_just(directive, names, cx) {
                    remove(directive, fixer, cx);
                } else {
                    fixer.remove(with_its_comma(place, directive.comment.span, cx));
                }
            },
        );
    }
}

/// Where a name is in a comment, not counting the start of a longer one.
fn place_of(name: &str, comment: &str) -> Option<Span> {
    let mut found = comment.match_indices(name).map(|(at, _)| at);
    let is_whole = |at: &usize| {
        let next = comment.as_bytes().get(at + name.len());
        next.is_none_or(|next| !next.is_ascii_alphanumeric() && *next != b'_')
    };
    let at = found.find(is_whole)?;
    Some(Span::new(at as u32, (at + name.len()) as u32))
}

/// `match?`: whether these are all that the directive names.
fn names_just(directive: &Directive, names: &[String], cx: &Cx<'_>) -> bool {
    let sorted = |names: &[String]| {
        let mut names = names.to_vec();
        names.sort_unstable();
        names.dedup();
        names
    };
    directive.is_for_all() || sorted(&cx.directives().cops_of(directive)) == sorted(names)
}

/// The directive without a reason.
fn at(directive: &Directive) -> Span {
    let (start, end) = directive.place();
    let comment = directive.comment.span.start;
    Span::new(comment + start as u32, comment + end as u32)
}

/// Takes out a directive with its reason, and leaves other text of the comment.
fn remove(directive: &Directive, fixer: &mut Fixer, cx: &Cx<'_>) {
    let mut at = at(directive);
    let end = directive.comment.span.end;
    let rest = cx.text(Span::new(at.end, end));
    let mut rest = rest.trim_start_matches(is_space);
    if rest.starts_with("--") {
        (at.end, rest) = (end, "");
    }
    if rest.is_empty() || rest.starts_with('#') {
        let side = Side::Right;
        let space = Space {
            side,
            ..Space::default()
        };
        fixer.remove(with_surrounding_space(cx, at, space));
    } else {
        fixer.replace(at, "#");
    }
}

/// A name with the spaces around it and a comma. The whole comment, if it has none.
fn with_its_comma(name: Span, comment: Span, cx: &Cx<'_>) -> Span {
    let blank = |c| matches!(c, ' ' | '\t');
    let before = cx.text(Span::new(comment.start, name.start));
    let before = before.trim_end_matches(blank);
    let after = cx.text(Span::new(name.end, comment.end));
    let rest = after.trim_start_matches(blank);
    let start = comment.start + before.len() as u32;
    let end = comment.end - rest.len() as u32;
    if before.ends_with(',') {
        Span::new(start - 1, end)
    } else if let Some(rest) = rest.strip_prefix(',') {
        let start = if rest.starts_with(' ') {
            start
        } else {
            start + 1
        };
        Span::new(start, end + 1)
    } else {
        comment
    }
}
