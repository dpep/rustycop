//! Adapted from RuboCop's `style/empty_string_inside_interpolation.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::util::is_space;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/EmptyStringInsideInterpolation", |config| {
        let styles = [("trailing_conditional", false), ("ternary", true)];
        Ok(EmptyStringInsideInterpolation {
            prefers_ternary: EnforcedStyle::new(config, &styles)?.chosen(),
        })
    })
}

struct EmptyStringInsideInterpolation {
    prefers_ternary: bool,
}

const INTERPOLATED: &[Kind] = &[Kind::Dstr, Kind::Dsym, Kind::Regexp, Kind::Xstr];

impl Cop for EmptyStringInsideInterpolation {
    fn interests(&self) -> Interests {
        Interests::new().kinds(INTERPOLATED)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        for interpolation in node.children().filter(|it| it.kind() == Kind::Begin) {
            let choices = interpolation.children().filter(|it| it.kind() == Kind::If);
            for choice in choices {
                match (self.prefers_ternary, choice.is_modifier_form()) {
                    (true, true) => check_modifier(interpolation, choice, cx),
                    (false, false) => check_branches(choice, cx),
                    _ => {}
                }
            }
        }
    }
}

fn check_modifier<'a>(interpolation: Node<'a>, choice: Node<'a>, cx: &mut Cx<'a>) {
    let message = "Do not use trailing conditionals in string interpolation.";
    cx.offense_with_fix(interpolation, message, |fixer, cx| {
        if interpolated_inside(choice).any(Node::is_modifier_form) {
            return;
        }
        let (Some(condition), Some(body)) = (choice.condition(), choice.if_branch()) else {
            return;
        };
        let (condition, body) = (condition.source(), with_parentheses(body, cx));
        let code = match choice.is_unless() {
            true => format!("{condition} ? '' : {body}"),
            false => format!("{condition} ? {body} : ''"),
        };
        fixer.replace(choice, code);
    });
}

fn check_branches<'a>(choice: Node<'a>, cx: &mut Cx<'a>) {
    let (yes, no) = (choice.if_branch(), choice.else_branch());
    for (empty, outcome, keyword) in [(yes, no, "unless"), (no, yes, "if")] {
        let Some(outcome) = outcome.filter(|it| it.is_single_line()) else {
            continue;
        };
        if !empty.is_some_and(is_empty) {
            continue;
        }
        let message = "Do not return empty strings in string interpolation.";
        cx.offense_with_fix(choice, message, |fixer, _| {
            let Some(condition) = choice.condition() else {
                return;
            };
            if interpolated_inside(condition).any(has_empty_branch) {
                return;
            }
            let (all, kept) = (choice.span(), outcome.span());
            fixer.remove(Span::new(all.start, kept.start));
            let rest = Span::new(kept.end, all.end);
            fixer.replace(rest, format!(" {keyword} {}", condition.source()));
        });
    }
}

/// Every `if` or the like below a node that is all or a statement of an interpolation
fn interpolated_inside(node: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    let choices = node.descendants().filter(|it| it.kind() == Kind::If);
    choices.filter(|it| {
        let around = it.parent().and_then(Node::parent);
        around.is_some_and(|it| it.is_any(INTERPOLATED))
    })
}

fn has_empty_branch(choice: Node<'_>) -> bool {
    let branches = [choice.if_branch(), choice.else_branch()];
    !choice.is_modifier_form() && branches.into_iter().flatten().any(is_empty)
}

fn is_empty(branch: Node<'_>) -> bool {
    branch.kind() == Kind::Nil || branch.str_value() == Some("")
}

/// `ternary_branch_source`
fn with_parentheses(body: Node<'_>, cx: &Cx<'_>) -> String {
    let arguments = body.first_argument().zip(body.last_argument());
    let Some((first, last)) =
        arguments.filter(|_| body.is_command_call() && body.kind() != Kind::Defined)
    else {
        return body.source().to_owned();
    };
    let arguments = first.span().to(last.span());
    let method = cx.text(Span::new(body.span().start, arguments.start));
    let method = method.trim_end_matches(is_space);
    format!("{method}({})", cx.text(arguments))
}
