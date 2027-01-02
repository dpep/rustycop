//! Adapted from RuboCop's `lint/useless_assignment.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::name_similarity::KnownNames;
use crate::plugin::{
    Assignment, Cop, CopDef, Cx, Fixer, Interests, Kind, Node, NodeId, Part, Scope, Span, Variable,
};
use std::cell::LazyCell;
use std::collections::HashSet;
use std::ops::Deref;

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/UselessAssignment", |_| Ok(UselessAssignment))
}

struct UselessAssignment;

impl Cop for UselessAssignment {
    fn interests(&self) -> Interests {
        Interests::new()
    }

    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        for scope in cx.scopes() {
            // Most scopes have nothing to report, so this stays lazy all the way.
            let names = LazyCell::new(|| KnownNames::new(names_like_variables(scope)));
            for variable in scope.variables().filter(|it| !it.should_be_unused()) {
                for assignment in variable.assignments().rev() {
                    check(assignment, &names, cx);
                }
            }
        }
    }
}

/// The assignments reported so far whose value is a call or another assignment.
/// Nothing within their source is reported until they are fixed.
#[derive(Default)]
struct Chains(HashSet<NodeId>);

fn is_in_chain(node: Node<'_>, cx: &mut Cx<'_>) -> bool {
    let chains = &cx.state::<Chains>().0;
    let mut around = std::iter::once(node).chain(node.ancestors());
    !chains.is_empty() && around.any(|node| chains.contains(&node.id()))
}

fn check<'a>(
    assignment: Assignment<'a>,
    names: &impl Deref<Target = KnownNames<'a>>,
    cx: &mut Cx<'a>,
) {
    let node = assignment.node();
    if assignment.is_used() || is_in_chain(node, cx) || is_in_loop_condition(assignment) {
        return;
    }
    let message = message(assignment, names, cx);
    cx.offense_with_fix(assignment.name_span(), message, |fixer, cx| {
        if is_correctable(node) {
            fix(assignment, fixer, cx);
        }
    });
    let is_chained = |value: Node<'a>| matches!(value.kind(), Kind::Send | Kind::Lvasgn);
    if node.rhs().is_some_and(is_chained) {
        cx.state::<Chains>().0.insert(node.id());
    }
}

/// The condition of the nearest loop reads the variable.
fn is_in_loop_condition(assignment: Assignment<'_>) -> bool {
    let stops = |node: &Node<'_>| Kind::LOOP.contains(&node.kind()) || node.kind().is_any_def();
    let around = assignment.node().ancestors().find(stops);
    let condition = around.and_then(Node::condition);
    let name = Some(assignment.variable().name());
    condition.is_some_and(|condition| {
        let mut nodes = condition.each_node();
        nodes.any(|node| node.kind() == Kind::Lvar && node.name() == name)
    })
}

// --- the message ---

fn message<'a>(
    assignment: Assignment<'_>,
    names: &impl Deref<Target = KnownNames<'a>>,
    cx: &Cx<'_>,
) -> String {
    let variable = assignment.variable();
    let name = variable.name();
    let advice = if assignment.is_multiple_assignment() {
        format!(" Use `_` or `_{name}` as a variable name to indicate that it won't be used.")
    } else if assignment.is_operator_assignment() {
        operator_advice(assignment, cx).unwrap_or_default()
    } else {
        let similar = names.most_like(name);
        similar.map_or(String::new(), |name| format!(" Did you mean `{name}`?"))
    };
    format!("Useless assignment to variable - `{name}`.{advice}")
}

/// At the end of a method, `a += 1` may as well be `a + 1`.
fn operator_advice(assignment: Assignment<'_>, cx: &Cx<'_>) -> Option<String> {
    let body = assignment.variable().scope().body()?;
    let last = match body.kind() {
        Kind::Begin => body.children().last()?,
        _ => body,
    };
    let node = assignment.outer_node().filter(|node| node.is(last))?;
    let operator = cx.text(node.loc(Part::Operator)?);
    let plain = operator.strip_suffix('=').unwrap_or(operator);
    Some(format!(" Use `{plain}` instead of `{operator}`."))
}

fn names_like_variables(scope: Scope<'_>) -> Vec<&str> {
    let bare_call = |node: &Node<'_>| {
        node.kind() == Kind::Send && node.receiver().is_none() && !node.has_arguments()
    };
    let calls = scope.nodes().filter(bare_call);
    calls
        .filter_map(Node::name)
        .chain(scope.variables().map(Variable::name))
        .collect()
}

// --- the fix ---

/// Without `a`, `a = 1, b = 2` isn't valid, and neither is `a ||= 1` when nothing else
/// declares it.
fn is_correctable(node: Node<'_>) -> bool {
    let in_list = |node: Node<'_>| {
        node.kind() == Kind::Lvasgn
            && node.rhs().is_some_and(|value| value.kind() == Kind::Array)
            && node.descendants().any(Node::is_assignment)
    };
    let parent = node.parent().map(Node::kind);
    !matches!(parent, Some(Kind::OrAsgn | Kind::AndAsgn))
        && !in_list(node)
        && !node.ancestors().any(in_list)
}

fn fix(assignment: Assignment<'_>, fixer: &mut Fixer, cx: &Cx<'_>) {
    let node = assignment.node();
    if assignment.is_exception_assignment() {
        remove_exception_variable(node, fixer);
    } else if assignment.is_multiple_assignment()
        || assignment.is_rest_assignment()
        || assignment.is_for_assignment()
    {
        fixer.replace(node, "_");
    } else if assignment.is_operator_assignment() {
        remove_equals_sign(assignment, fixer);
    } else if assignment.is_regexp_capture() {
        let regexp = assignment.name_span();
        let group = format!("(?<{}>", assignment.variable().name());
        fixer.replace(regexp, cx.text(regexp).replacen(&group, "(?:", 1));
    } else {
        remove_assignment(assignment, fixer);
    }
}

/// `rescue Foo => e` becomes `rescue Foo`.
fn remove_exception_variable(node: Node<'_>, fixer: &mut Fixer) {
    let Some(clause) = node.parent() else { return };
    let exceptions = clause.first_child().filter(|first| !first.is(node));
    let before = exceptions
        .map(Node::span)
        .or_else(|| clause.loc(Part::Keyword));
    if let Some(before) = before {
        fixer.remove(before.at_end().to(node.span()));
    }
}

/// `a += b` becomes `a + b`.
fn remove_equals_sign(assignment: Assignment<'_>, fixer: &mut Fixer) {
    let Some(whole) = assignment.outer_node() else {
        return;
    };
    if let (Some(operator), Some(value)) = (whole.loc(Part::Operator), whole.rhs()) {
        fixer.remove_trailing(operator, 1);
        if needs_parentheses_as_operand(value) {
            fixer.wrap(value, "(", ")");
        }
    }
}

fn needs_parentheses_as_operand(value: Node<'_>) -> bool {
    use Kind::*;
    let value = match value.send_node() {
        Some(_) if !value.has_braces() => return true,
        Some(call) => call,
        None => value,
    };
    let kind = value.kind();
    if kind.is_call() || matches!(kind, Yield | Super) {
        let is_setter = kind.is_call() && value.is_assignment_method();
        let has_bare_arguments =
            value.has_arguments() && !value.is_parenthesized() && !value.is_method("[]");
        return value.is_prefix_not() || (!is_setter && has_bare_arguments);
    }
    if value.is_assignment() {
        return kind == OpAsgn;
    }
    let stands_alone = matches!(
        kind,
        Const | SelfRef | Begin | Kwbegin | Zsuper | Array | Hash | Dstr | Dsym | Xstr | Regexp
    );
    !stands_alone && !kind.is_basic_literal() && !Kind::VARIABLE.contains(&kind)
}

/// `a = b` becomes `b`.
fn remove_assignment(assignment: Assignment<'_>, fixer: &mut Fixer) {
    let node = assignment.node();
    // RuboCop crashes without one, as in `for (a, b), c in d`.
    let Some(value) = node.rhs() else { return };
    let target = Span::new(assignment.name_span().start, value.span().start);
    let (open, close) = if value.kind() == Kind::Array && !value.is_bracketed() {
        ("[", "]")
    } else if needs_parentheses_alone(node, value) {
        ("(", ")")
    } else {
        fixer.remove(target);
        return;
    };
    fixer.replace(target, open);
    fixer.insert_after(value, close);
}

fn needs_parentheses_alone(node: Node<'_>, value: Node<'_>) -> bool {
    if value.kind() == Kind::Rescue {
        !allows_rescue_modifier(node)
    } else {
        is_ambiguous_argument(node, value)
    }
}

/// Whether `b rescue c` can stand where `a = b rescue c` does.
fn allows_rescue_modifier(node: Node<'_>) -> bool {
    use Kind::*;
    let Some(parent) = node.parent() else {
        return true;
    };
    let kind = parent.kind();
    if parent.is_assignment() {
        return true;
    }
    if kind.is_conditional() {
        return !parent.condition().is_some_and(|c| c.is(node));
    }
    kind.is_any_block()
        || kind.is_any_def()
        || matches!(
            kind,
            Begin | Kwbegin | Class | Module | Sclass | When | InPattern | For | Resbody | Ensure
        )
}

/// `foo a = {}` can't become `foo {}`.
fn is_ambiguous_argument(node: Node<'_>, value: Node<'_>) -> bool {
    use Kind::*;
    let Some(call) = node.parent() else {
        return false;
    };
    let is_keyword = match call.kind() {
        Return | Break | Next => true,
        Send | Csend if call.is_operator_method() || call.is_setter_method() => return false,
        Send | Csend | Super | Yield => false,
        _ => return false,
    };
    if call.is_parenthesized() || !call.first_argument().is_some_and(|first| first.is(node)) {
        return false;
    }
    let source = value.source();
    starts_with_modifier(source) || (!is_keyword && starts_like_something_else(source))
}

fn starts_with_modifier(source: &str) -> bool {
    let end = source.find(|c: char| !c.is_alphanumeric() && c != '_');
    let word = &source[..end.unwrap_or(source.len())];
    matches!(word, "if" | "unless" | "while" | "until")
}

/// A block, a binary operator, or a range that has a start.
fn starts_like_something_else(source: &str) -> bool {
    let operator_and_space = |source: &str| {
        let after = source.strip_prefix(['/', '+', '-']);
        after.is_some_and(|after| after.starts_with([' ', '\t', '\r', '\n', '\x0c', '\x0b']))
    };
    source.starts_with('{')
        || source.starts_with("/=")
        || source.starts_with("..")
        || operator_and_space(source)
}
