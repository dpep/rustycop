//! Adapted from RuboCop's `style/if_with_semicolon.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::ignored_node::{ignore_node, is_part_of_ignored_node};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/IfWithSemicolon", |_config| Ok(IfWithSemicolon))
}

struct IfWithSemicolon;

impl Cop for IfWithSemicolon {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::If])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(semicolon) = node.loc(Part::Begin).filter(|it| cx.text(*it) == ";") else {
            return;
        };
        let is_in_if = node.parent().is_some_and(|it| it.kind() == Kind::If);
        if is_in_if || node.is_modifier_form() || is_part_of_ignored_node(cx, node) {
            return;
        }
        let Some(condition) = node.condition() else {
            return;
        };
        let branches: Vec<Node<'a>> = node.branches().into_iter().flatten().collect();
        let needs_newline = branches.iter().any(|branch| {
            branch.kind() == Kind::Begin || branch.kind() == Kind::Return && branch.has_arguments()
        });
        let needs_if = branches
            .iter()
            .any(|branch| branch.kind() == Kind::Masgn || branch.kind().is_any_block());
        let other = node.else_branch();
        let instead = match needs_newline {
            true => "a newline",
            false if needs_if || other.is_some_and(|it| it.is_any(&[Kind::If, Kind::Begin])) => {
                "`if/else`"
            }
            false => "a ternary operator",
        };
        let message = format!(
            "Do not use `{} {};` - use {instead} instead.",
            node.keyword().unwrap_or_default(),
            condition.source()
        );
        cx.offense_with_fix(node, message, |fixer, _| {
            if needs_newline || needs_if {
                fixer.replace(semicolon, "\n");
            } else if other.is_some_and(|it| it.kind() == Kind::If) {
                fixer.replace(node, with_elsif(node, condition));
            } else {
                fixer.replace(node, ternary(node, condition));
            }
        });
        ignore_node(cx, node);
    }
}

/// `correct_elsif`
fn with_elsif(node: Node<'_>, condition: Node<'_>) -> String {
    let branch = node.if_branch().map_or("", Node::source);
    let mut code = format!("if {}\n  {branch}\n", condition.source());
    let mut next = node.else_branch();
    while let Some(other) = next {
        if other.kind() != Kind::If {
            code += &format!("else\n  {}\n", other.source());
            break;
        }
        let condition = other.condition().map_or("", Node::source);
        let branch = other.if_branch().map_or("", Node::source);
        code += &format!("elsif {condition}\n  {branch}\n");
        next = other.else_branch();
    }
    code + "end"
}

fn ternary(node: Node<'_>, condition: Node<'_>) -> String {
    let code = |branch: Option<Node<'_>>| branch.map_or("nil".to_owned(), operand);
    let condition = match condition.is_assignment() {
        true => format!("({})", condition.source()),
        false => operand(condition),
    };
    let ternary = format!(
        "{condition} ? {} : {}",
        code(node.place(1)),
        code(node.place(2))
    );
    let is_operand = node.parent().is_some_and(|parent| match parent.kind() {
        Kind::And | Kind::Or => true,
        Kind::Send | Kind::Csend if !parent.is_prefix_not() => {
            parent.receiver().is_some_and(|it| it.is(node))
                || parent.is_operator_method()
                    && !matches!(parent.method_name(), Some("[]" | "[]="))
        }
        _ => false,
    });
    match is_operand {
        true => format!("({ternary})"),
        false => ternary,
    }
}

/// `ternary_operand`
fn operand(node: Node<'_>) -> String {
    if binds_looser(node) {
        return format!("({})", node.source());
    }
    let arguments = node.first_argument().filter(|_| needs_parentheses(node));
    match node.selector().zip(arguments) {
        Some((name, first)) => {
            let code = node.source();
            let at = |offset: u32| (offset - node.span().start) as usize;
            let (name, arguments) = (at(name.end), at(first.span().start));
            format!("{}({})", &code[..name], &code[arguments..])
        }
        None => node.source().to_owned(),
    }
}

/// `lower_precedence_than_ternary?`
fn binds_looser(node: Node<'_>) -> bool {
    use Kind::*;
    let is_looser = match node.kind() {
        And | Or | If | Rescue | MatchPattern | MatchPatternP | While | Until | WhilePost
        | UntilPost => true,
        Send if node.is_prefix_not() => true,
        Send if node.is_prefix_bang() => node
            .receiver()
            .is_some_and(|it| needs_parentheses(it) || binds_looser(it)),
        _ => false,
    };
    is_looser || assigns_command(node) || is_keyword_command(node)
}

/// `command_assignment?`
fn assigns_command(node: Node<'_>) -> bool {
    if !node.is_assignment() {
        return false;
    }
    let value = match node.kind().is_call() {
        true => node.last_argument(),
        false => node.rhs(),
    };
    let value = value.map(|value| match value.kind() {
        Kind::Rescue => value.body().unwrap_or(value),
        _ => value,
    });
    value.is_some_and(|value| {
        value.kind() == Kind::Array && !value.is_bracketed() || is_command_value(value)
    })
}

fn is_command_value(value: Node<'_>) -> bool {
    let value = value.send_node().unwrap_or(value);
    if assigns_command(value) {
        return true;
    }
    let is_operation =
        || value.kind().is_call() && value.is_binary_operation() && value.loc(Part::Dot).is_none();
    value.kind() != Kind::Defined
        && (is_keyword_command(value) || !is_operation() && needs_parentheses(value))
}

fn is_keyword_command(node: Node<'_>) -> bool {
    node.is_any(&[Kind::Yield, Kind::Super, Kind::Defined])
        && node.has_arguments()
        && !node.is_parenthesized()
}

/// `require_argument_parentheses?`
fn needs_parentheses(node: Node<'_>) -> bool {
    node.kind().is_call()
        && !node.is_arithmetic_operation()
        && !node.is_setter_method()
        && !node.is_parenthesized()
        && node.has_arguments()
        && !matches!(node.method_name(), Some("[]" | "[]="))
}
