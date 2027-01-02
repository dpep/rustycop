//! Adapted from RuboCop's `style/if_inside_else.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::ast_with_comments::range_with_comments;
use crate::cops::support::if_then_corrector::on_several_lines;
use crate::cops::support::ignored_node::{ignore_node, is_part_of_ignored_node};
use crate::cops::support::range_help::{by_whole_lines, by_whole_lines_with_newline};
use crate::cops::support::util::{begins_its_line, is_space};
use crate::plugin::{Cop, CopDef, Cx, Fixer, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/IfInsideElse", |config| {
        Ok(IfInsideElse {
            allows_modifier: config.is_on("AllowIfModifier"),
        })
    })
}

struct IfInsideElse {
    allows_modifier: bool,
}

impl Cop for IfInsideElse {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::If])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if node.is_ternary() || node.is_unless() {
            return;
        }
        let Some(inner) = node.else_branch().filter(|it| it.is_if()) else {
            return;
        };
        let (Some(other), Some(keyword), Some(condition)) = (
            node.loc(Part::Else),
            inner.loc(Part::Keyword),
            inner.condition(),
        ) else {
            return;
        };
        let is_modifier = inner.is_modifier_form();
        let between = Span::new((other.end + 1).min(keyword.start), keyword.start);
        if is_modifier && self.allows_modifier
            || !is_modifier && !cx.comments_in(between).is_empty()
        {
            return;
        }
        let message = "Convert `if` nested inside `else` to `elsif`.";
        cx.offense_with_fix(keyword, message, |fixer, cx| {
            if is_part_of_ignored_node(cx, node) {
                return;
            }
            let moved = match inner.has_then() {
                true => {
                    fixer.replace(inner, on_several_lines(inner, 0, cx));
                    true
                }
                false if is_modifier => move_modifier(fixer, inner, condition, other, cx),
                false => move_lines(fixer, inner, condition, other, cx),
            };
            if moved {
                ignore_node(cx, node);
            }
        });
    }
}

/// `correct_to_elsif_from_modifier_form`
fn move_modifier(
    fixer: &mut Fixer,
    inner: Node<'_>,
    condition: Node<'_>,
    other: Span,
    cx: &Cx<'_>,
) -> bool {
    let Some(branch) = inner.if_branch().filter(|_| begins_its_line(cx, inner)) else {
        return false;
    };
    fixer.replace(other, format!("elsif {}", condition.source()));
    fixer.remove(Span::new(branch.span().end, condition.span().end));
    true
}

/// `correct_to_elsif_from_if_inside_else_form`
fn move_lines<'a>(
    fixer: &mut Fixer,
    inner: Node<'a>,
    condition: Node<'a>,
    other: Span,
    cx: &mut Cx<'a>,
) -> bool {
    let Some(end) = inner.loc(Part::End) else {
        return false;
    };
    let head = Span::new(inner.span().start, condition.span().end);
    let branch = inner.if_branch();
    let branch = branch.map(|branch| range_with_comments(cx, branch));
    let mut moved = [Some(head), Some(end), branch].into_iter().flatten();
    if !moved.all(|at| has_own_lines(at, cx)) {
        return false;
    }
    fixer.replace(other, format!("elsif {}", condition.source()));
    match branch {
        Some(branch) => {
            fixer.replace(head, cx.text(branch));
            fixer.remove(by_whole_lines_with_newline(cx, branch));
        }
        None => fixer.remove(by_whole_lines_with_newline(cx, head)),
    }
    fixer.remove(condition);
    fixer.remove(by_whole_lines_with_newline(cx, end));
    true
}

fn has_own_lines(at: Span, cx: &Cx<'_>) -> bool {
    let after = cx.text(Span::new(at.end, by_whole_lines(cx, at).end));
    let after = after.trim_start_matches(is_space);
    begins_its_line(cx, at) && (after.is_empty() || after.starts_with('#'))
}
