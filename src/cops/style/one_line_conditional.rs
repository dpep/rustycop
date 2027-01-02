//! Adapted from RuboCop's `style/one_line_conditional.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::alignment::Alignment;
use crate::cops::support::if_then_corrector::on_several_lines;
use crate::cops::support::ignored_node::{ignore_node, is_part_of_ignored_node};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/OneLineConditional", |config| {
        Ok(OneLineConditional {
            takes_lines: config.is_on("AlwaysCorrectToMultiline"),
            alignment: Alignment::new(config),
        })
    })
}

struct OneLineConditional {
    takes_lines: bool,
    alignment: Alignment,
}

impl Cop for OneLineConditional {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::If])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(other) = node.else_branch().filter(|_| !node.is_ternary()) else {
            return;
        };
        let is_group = node.if_branch().is_some_and(|it| it.kind() == Kind::Begin);
        if node.is_modifier_form() || node.is_elsif() || is_group || !node.is_single_line() {
            return;
        }
        let takes_lines = self.takes_lines
            || other.is_elsif()
            || other.kind() == Kind::Begin && other.children().count() > 1;
        let keyword = node.keyword().unwrap_or_default();
        let better = match takes_lines {
            true => format!("multi-line `{keyword}`"),
            false => "the ternary operator (`?:`)".to_owned(),
        };
        let message =
            format!("Favor {better} over single-line `{keyword}/then/else/end` constructs.");
        cx.offense_with_fix(node, message, |fixer, cx| {
            if is_part_of_ignored_node(cx, node) {
                return;
            }
            let better = match takes_lines {
                true => on_several_lines(node, self.alignment.width.max(0) as usize, cx),
                false => ternary(node),
            };
            fixer.replace(node, better);
            ignore_node(cx, node);
        });
    }
}

fn ternary(node: Node<'_>) -> String {
    let [condition, yes, no] = [0, 1, 2].map(|n| operand(node.place(n)));
    let ternary = format!("{condition} ? {yes} : {no}");
    match node
        .parent()
        .is_some_and(|parent| binds_tighter(parent, node))
    {
        true => format!("({ternary})"),
        false => ternary,
    }
}

fn binds_tighter(parent: Node<'_>, node: Node<'_>) -> bool {
    use Kind::*;
    let is_node = |it: Option<Node<'_>>| it.is_some_and(|it| it.is(node));
    match parent.kind() {
        And | Or => true,
        Send if parent.is_operator_method() => true,
        Send | Csend => is_node(parent.receiver()),
        Const | Casgn => is_node(parent.namespace()),
        If => parent.is_ternary() && is_node(parent.condition()),
        _ => false,
    }
}

/// `expr_replacement`
fn operand(node: Option<Node<'_>>) -> String {
    match node {
        None => "nil".to_owned(),
        Some(node) if needs_parentheses(node) => format!("({})", node.source()),
        Some(node) => node.source().to_owned(),
    }
}

fn needs_parentheses(node: Node<'_>) -> bool {
    use Kind::*;
    let has_bare_arguments = || node.has_arguments() && !node.is_parenthesized();
    match node.kind() {
        And | Or | If | Rescue | While | Until | WhilePost | UntilPost | MatchPattern
        | MatchPatternP => true,
        _ if node.is_assignment() => true,
        Send | Csend if has_bare_arguments() && !node.is_operator_method() => true,
        _ => node.is_keyword() && (node.is_prefix_not() || has_bare_arguments()),
    }
}
