//! Adapted from RuboCop's `layout/closing_heredoc_indentation.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::heredoc;
use crate::cops::support::util::is_space;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/ClosingHeredocIndentation", |_config| {
        Ok(ClosingHeredocIndentation)
    })
}

struct ClosingHeredocIndentation;

impl Cop for ClosingHeredocIndentation {
    fn interests(&self) -> Interests {
        Interests::new()
    }

    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        for heredoc in heredoc::all(cx) {
            check(heredoc, cx);
        }
    }
}

fn check<'a>(node: Node<'a>, cx: &mut Cx<'a>) {
    if !["<<-", "<<~"]
        .iter()
        .any(|it| node.source().starts_with(it))
    {
        return;
    }
    let Some(end) = node.loc(Part::HeredocEnd) else {
        return;
    };
    let opening = cx.line_text(node.first_line());
    let closing = cx.line_text(cx.line(end.start));
    let (wanted, indentation) = (indent_level(opening), indent_level(closing));
    let is_argument = node.is_argument();
    if wanted == indentation
        || (is_argument || node.is_chained())
            && indent_level(cx.line_text(statement(node).first_line())) == indentation
    {
        return;
    }
    let trim = |line: &'a str| line.trim_matches(is_space);
    let (closes, opens) = (trim(closing), trim(opening));
    let or = if is_argument {
        " or beginning of method definition"
    } else {
        ""
    };
    let message = format!("`{closes}` is not aligned with `{opens}`{or}.");
    cx.offense_with_fix(end, message, |fixer, _| {
        let indented = " ".repeat(wanted) + &closing[indentation..];
        fixer.replace(end, indented);
    });
}

/// `find_node_used_heredoc_argument`: the outermost of the calls around it.
fn statement(heredoc: Node<'_>) -> Node<'_> {
    let mut calls = heredoc.ancestors();
    let call = calls.next().unwrap_or(heredoc);
    let outer = calls.take_while(|it| it.kind() == Kind::Send);
    outer.last().unwrap_or(call)
}

fn indent_level(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}
