//! Adapted from RuboCop's `layout/empty_line_after_guard_clause.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::range_help::by_whole_lines;
use crate::cops::support::source_lines::{code_line, is_blank};
use crate::plugin::{Comment, Cop, CopDef, Cx, Interests, Kind, Mode, Node, Part};
use crate::plugin::{RubyRegex, WrittenDirective};
use std::sync::LazyLock;

const MESSAGE: &str = "Add empty line after guard clause.";

static SIMPLECOV: LazyLock<RubyRegex> = LazyLock::new(|| {
    RubyRegex::new(r"\A#\s*(?::nocov:|simplecov\s*:\s*(?:disable|enable)\b)")
        .expect("the pattern is fixed")
});

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/EmptyLineAfterGuardClause", |_config| {
        Ok(EmptyLineAfterGuardClause)
    })
}

struct EmptyLineAfterGuardClause;

impl Cop for EmptyLineAfterGuardClause {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::If])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let in_sequence = |parent: Node<'_>| parent.is_any(&[Kind::Begin, Kind::Kwbegin]);
        if !node.parent().is_some_and(in_sequence)
            || !node.if_branch().is_some_and(Node::is_guard_clause)
        {
            return;
        }
        let Some(next) = node.right_sibling() else {
            return;
        };
        let last = node.last_line();
        if next.if_branch().is_some_and(is_guard) || last == next.first_line() {
            return;
        }
        let heredoc = node
            .is_modifier_form()
            .then(|| last_heredoc(node))
            .flatten();
        let heredoc = heredoc.and_then(|heredoc| {
            let body = heredoc.loc(Part::HeredocBody)?;
            Some((body, heredoc.loc(Part::HeredocEnd)?))
        });
        let (last, at, whole) = match heredoc {
            Some((body, end)) => {
                let lines = cx.line(body.end) - cx.line(body.start);
                (last + lines + 1, end, body)
            }
            None => (
                last,
                node.loc(Part::End).unwrap_or(node.span()),
                node.span(),
            ),
        };
        if is_empty(last + 1, cx)
            || allowed_directive(last + 1, cx).is_some() && is_empty(last + 2, cx)
        {
            return;
        }
        cx.offense_with_fix(at, MESSAGE, |fixer, cx| {
            let whole = by_whole_lines(cx, whole);
            let comment = allowed_directive(cx.line(whole.end) + 1, cx);
            fixer.insert_after(comment.map_or(whole, |comment| comment.span), "\n");
        });
    }
}

/// `contains_guard_clause?`, for the branch: here it may have many lines.
fn is_guard(branch: Node<'_>) -> bool {
    branch.is_guard_clause()
        || branch.is_any(&[Kind::Return, Kind::Break, Kind::Next])
        || branch.kind() == Kind::Send && (branch.is_command("raise") || branch.is_command("fail"))
}

fn is_empty(line: u32, cx: &Cx<'_>) -> bool {
    code_line(cx, line).is_none_or(is_blank)
}

/// A comment on this line that may stand between the clause and the empty line.
fn allowed_directive<'a>(line: u32, cx: &Cx<'a>) -> Option<&'a Comment> {
    let comment = cx.comment_on_line(line)?;
    let directive = cx.directive(comment);
    let directive = directive.and_then(|at| WrittenDirective::each(cx.text(at)).next());
    let enables = directive.is_some_and(|it| matches!(it.mode(), Mode::Enable | Mode::EnableNext));
    (enables || SIMPLECOV.is_match(cx.text(*comment))).then_some(comment)
}

/// `last_heredoc_argument`
fn last_heredoc(node: Node<'_>) -> Option<Node<'_>> {
    let mut node = match node.kind() {
        Kind::If => {
            let branch = node.if_branch()?;
            let condition = node.condition()?;
            if branch.kind() == Kind::And {
                branch.first_child()?
            } else if condition.heredocs().next().is_some() {
                condition
            } else {
                branch.children().last()?
            }
        }
        _ => node,
    };
    while node.kind() == Kind::Begin {
        node = node.first_child()?;
    }
    if node.is_heredoc() {
        return Some(node);
    }
    let found = node.arguments().find_map(last_heredoc);
    found.or_else(|| last_heredoc(node.receiver()?))
}
