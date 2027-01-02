//! Adapted from RuboCop's `style/parentheses_around_condition.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::parentheses::{inside_parentheses, remove_parentheses, separate_words};
use crate::cops::support::safe_assignment::is_safe_assignment;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/ParenthesesAroundCondition", |config| {
        let name = "Lint/AssignmentInCondition";
        let other = config.for_cop(name);
        let other_allows = config.is_enabled(name) && other.is_on("AllowSafeAssignment");
        Ok(ParenthesesAroundCondition {
            keeps_safe_assignment: config.is_on("AllowSafeAssignment") || other_allows,
            allows_multiline: config.is_on("AllowInMultilineConditions"),
        })
    })
}

struct ParenthesesAroundCondition {
    keeps_safe_assignment: bool,
    allows_multiline: bool,
}

impl Cop for ParenthesesAroundCondition {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::If, Kind::While, Kind::Until])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(condition) = node.condition().filter(|_| !node.is_ternary()) else {
            return;
        };
        let Some(inside) = inside_parentheses(condition) else {
            return;
        };
        let is_do_block =
            node.kind() != Kind::If && inside.kind().is_any_block() && inside.has_keywords();
        if is_do_block
            || is_modifier(inside)
            || inside.kind() == Kind::Masgn
            || assigns_command(inside)
            || separate_words(cx, condition)
            || self.keeps_safe_assignment && is_safe_assignment(condition)
            || self.allows_multiline && condition.is_multiline()
        {
            return;
        }
        let keyword = node.keyword().unwrap_or_default();
        let article = if keyword == "while" { "a" } else { "an" };
        let message =
            format!("Don't use parentheses around the condition of {article} `{keyword}`.");
        cx.offense_with_fix(condition, message, |fixer, cx| {
            remove_parentheses(fixer, condition, cx);
        });
    }
}

/// `modifier_op?`
fn is_modifier(node: Node<'_>) -> bool {
    use Kind::*;
    node.kind() == Rescue || node.is_any(&[If, While, Until]) && node.is_modifier_form()
}

/// `command_call_assignment?`: `a = b c`
fn assigns_command(node: Node<'_>) -> bool {
    let value = node.children().last().filter(|_| node.is_assignment());
    let value = value.and_then(|value| match value.kind() {
        Kind::Rescue => value.body(),
        _ => Some(value),
    });
    value.is_some_and(|value| assigns_command(value) || is_command(value))
}

/// `command_call?`
fn is_command(node: Node<'_>) -> bool {
    let call = node.send_node().unwrap_or(node);
    call.is_any(&[Kind::Send, Kind::Csend, Kind::Super, Kind::Yield])
        && call.has_arguments()
        && !call.is_parenthesized()
        && !call.is_operator_method()
        && !call.is_setter_method()
        && !call.is_method("[]")
}
