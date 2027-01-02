//! Adapted from RuboCop's `style/multiline_ternary_operator.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::heredoc::{all, ends_of};
use crate::cops::support::ignored_node::{ignore_node, is_part_of_ignored_node};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/MultilineTernaryOperator", |_config| {
        Ok(MultilineTernaryOperator)
    })
}

struct MultilineTernaryOperator;

impl Cop for MultilineTernaryOperator {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::If]).multiline()
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if !node.is_ternary() || !node.is_multiline() {
            return;
        }
        let (Some(condition), Some(yes), Some(no)) =
            (node.condition(), node.if_branch(), node.else_branch())
        else {
            return;
        };
        let stays = stays_ternary(node);
        let parts = [condition, yes, no];
        if parts
            .iter()
            .any(|part| has_heredoc_body_after(*part, node, stays))
            || has_outer_heredoc_body(node, cx)
        {
            return;
        }
        let [condition, yes, no] = parts.map(Node::source);
        let better = match stays {
            true => format!("{condition} ? {yes} : {no}"),
            false => format!("if {condition}\n  {yes}\nelse\n  {no}\nend"),
        };
        if better == node.source() {
            return;
        }
        let message = match stays {
            true => "Avoid multi-line ternary operators, use single-line instead.",
            false => "Avoid multi-line ternary operators, use `if` or `unless` instead.",
        };
        cx.offense_with_fix(node, message, |fixer, cx| {
            if is_part_of_ignored_node(cx, node) {
                return;
            }
            fixer.replace(node, better);
            if let Some(parent) = node.parent() {
                let lines = node.first_line()..parts[2].first_line();
                let comments = lines.filter_map(|line| cx.comment_on_line(line));
                let comments: Vec<String> = comments
                    .map(|comment| format!("{}\n", cx.text(*comment)))
                    .collect();
                fixer.insert_before(parent, comments.concat());
            }
            ignore_node(cx, node);
        });
    }
}

/// `enforce_single_line_ternary_operator?`: an `if` can't go there.
fn stays_ternary(node: Node<'_>) -> bool {
    use Kind::*;
    let Some(parent) = node.parent() else {
        return false;
    };
    match parent.kind() {
        Defined => !parent.is_parenthesized(),
        Send => !parent.is_assignment_method(),
        Return | Break | Next | Csend | Super | Yield => true,
        _ => false,
    }
}

/// `heredoc_body_outside_branch?`, for one branch.
fn has_heredoc_body_after(part: Node<'_>, ternary: Node<'_>, stays: bool) -> bool {
    ends_of(part).any(|end| end.end > part.span().end && !(stays && end.end > ternary.span().end))
}

/// `outer_heredoc_body_inside?`
fn has_outer_heredoc_body(ternary: Node<'_>, cx: &Cx<'_>) -> bool {
    let span = ternary.span();
    all(cx).any(|heredoc| {
        let body = heredoc.loc(Part::HeredocBody);
        !span.contains(heredoc.span()) && body.is_some_and(|body| span.overlaps(body))
    })
}
