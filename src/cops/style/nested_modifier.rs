//! Adapted from RuboCop's `style/nested_modifier.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::ignored_node::{ignore_node, is_part_of_ignored_node};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/NestedModifier", |_config| Ok(NestedModifier))
}

struct NestedModifier;

impl Cop for NestedModifier {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::If, Kind::While, Kind::Until])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if !is_modifier(node) {
            return;
        }
        let Some(outer) = node.parent().filter(|parent| is_modifier(*parent)) else {
            return;
        };
        if is_part_of_ignored_node(cx, node) {
            return;
        }
        let Some(keyword) = node.loc(Part::Keyword) else {
            return;
        };
        cx.offense_with_fix(keyword, "Avoid using nested modifiers.", |fixer, _| {
            let (Some(left), Some(right)) = (outer.condition(), node.condition()) else {
                return;
            };
            if node.kind() == Kind::If && outer.kind() == Kind::If {
                let at = Span::new(keyword.start, left.span().end);
                fixer.replace(at, combine(node, right, outer, left));
            }
        });
        ignore_node(cx, node);
    }
}

fn is_modifier(node: Node<'_>) -> bool {
    node.is_any(&[Kind::If, Kind::While, Kind::Until]) && node.is_modifier_form()
}

/// `new_expression`
fn combine(inner: Node<'_>, right: Node<'_>, outer: Node<'_>, left: Node<'_>) -> String {
    let keyword = outer.keyword().unwrap_or_default();
    let operator = if keyword == "if" { "&&" } else { "||" };
    let mut first = operand(left);
    if left.kind() == Kind::Or && operator == "&&" || is_low_precedence(left) {
        first = format!("({first})");
    }
    let is_negated = outer.keyword() != inner.keyword();
    let mut second = operand(right);
    if needs_parentheses(right, is_negated) {
        second = format!("({second})");
    }
    let bang = if is_negated { "!" } else { "" };
    format!("{keyword} {first} {operator} {bang}{second}")
}

fn operand(condition: Node<'_>) -> String {
    let is_command = condition.kind() == Kind::Send
        && condition.has_arguments()
        && !condition.is_operator_method();
    if !is_command {
        return condition.source().to_owned();
    }
    let receiver = condition.receiver();
    let receiver = receiver.map_or(String::new(), |it| format!("{}.", it.source()));
    let arguments: Vec<&str> = condition.arguments().map(Node::source).collect();
    let method = condition.method_name().unwrap_or_default();
    format!("{receiver}{method}({})", arguments.join(", "))
}

fn is_low_precedence(node: Node<'_>) -> bool {
    use Kind::*;
    let is_low = match node.kind() {
        And | Or => node.is_semantic_operator(),
        Send => node.is_prefix_not(),
        If => node.is_ternary(),
        Csend | Yield | Super => {
            node.has_arguments() && !node.is_parenthesized() && !node.is_operator_method()
        }
        _ => false,
    };
    is_low || node.is_assignment()
}

fn needs_parentheses(node: Node<'_>, is_negated: bool) -> bool {
    use Kind::*;
    // RuboCop looks for the name of a comparison among all children.
    let is_comparison = match node.kind() {
        Sym => matches!(
            node.name(),
            Some("==" | "===" | "!=" | "<=" | ">=" | ">" | "<")
        ),
        Send | Csend => node.is_comparison_method(),
        _ => false,
    };
    is_negated && node.kind() == And
        || node.kind() == Or
        || is_low_precedence(node)
        || is_comparison
}
