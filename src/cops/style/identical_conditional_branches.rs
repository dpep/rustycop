//! Adapted from RuboCop's `style/identical_conditional_branches.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::range_help::{
    Side, Space, by_whole_lines_with_newline, with_surrounding_space,
};
use crate::cops::support::rescue_node::is_rescue_modifier;
use crate::plugin::{Cop, CopDef, Cx, Fixer, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/IdenticalConditionalBranches", |_| {
        Ok(IdenticalConditionalBranches)
    })
}

struct IdenticalConditionalBranches;

#[derive(Clone, Copy, PartialEq)]
enum Position {
    AfterCondition,
    BeforeCondition,
}
use Position::*;

impl Cop for IdenticalConditionalBranches {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::If, Kind::Case, Kind::CaseMatch])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if node.kind() == Kind::If && node.is_elsif() {
            return;
        }
        // An empty branch does something else than the others.
        let Some(branches) = all_branches(node) else {
            return;
        };
        if let Some(tails) = duplicated(node, &branches, tail, cx) {
            report(node, &tails, AfterCondition, cx);
        }
        if is_last_child(node) && branches.iter().any(|branch| is_single(*branch)) {
            return;
        }
        let Some(heads) = duplicated(node, &branches, head, cx) else {
            return;
        };
        let Some(condition) = node.condition() else {
            return cx.hand_over("RuboCop's cop raises on a `case` without a subject");
        };
        if assigned(heads[0]).is_some_and(|assigned| reads(condition) == Some(assigned)) {
            return;
        }
        report(node, &heads, BeforeCondition, cx);
    }
}

/// The branches with those of each `elsif`, and of an `if` alone in an `else`. `None`
/// if there isn't a last `else` or a branch is empty.
fn all_branches(node: Node<'_>) -> Option<Vec<Node<'_>>> {
    if node.kind() != Kind::If {
        node.else_branch()?;
        return node.branches().into_iter().collect();
    }
    let mut rest = node.else_branch()?;
    let mut branches = vec![node.if_branch()?];
    while rest.kind() == Kind::If {
        branches.push(rest.place(1)?);
        rest = rest.place(2)?;
    }
    branches.push(rest);
    Some(branches)
}

fn tail(branch: Node<'_>) -> Option<Node<'_>> {
    match branch.kind() {
        Kind::Begin => branch.children().last(),
        _ => Some(branch),
    }
}

fn head(branch: Node<'_>) -> Option<Node<'_>> {
    match branch.kind() {
        Kind::Begin => branch.children().next(),
        _ => Some(branch),
    }
}

fn is_single(branch: Node<'_>) -> bool {
    branch.kind() != Kind::Begin || branch.children().count() == 1
}

/// `duplicated_expressions?`
fn duplicated<'a>(
    node: Node<'a>,
    branches: &[Node<'a>],
    part: impl Fn(Node<'a>) -> Option<Node<'a>>,
    cx: &mut Cx<'a>,
) -> Option<Vec<Node<'a>>> {
    let first = part(*branches.first()?)?;
    let is_same = |branch: &Node<'a>| part(*branch).is_some_and(|it| it.same_code(first));
    if !branches[1..].iter().all(is_same) {
        return None;
    }
    if first.is_assignment() {
        let Some(condition) = node.condition() else {
            cx.hand_over("RuboCop's cop raises on a `case` without a subject");
            return None;
        };
        let target = first.first_child()?.source();
        let mut read = condition.children().filter(|it| is_variable(*it));
        if read.any(|it| it.source() == target) {
            return None;
        }
    }
    branches.iter().map(|branch| part(*branch)).collect()
}

fn is_variable(node: Node<'_>) -> bool {
    node.is_any(&[Kind::Lvar, Kind::Ivar, Kind::Gvar, Kind::Cvar])
}

/// `assignable_condition_value`
fn reads(condition: Node<'_>) -> Option<&str> {
    if condition.kind().is_call() {
        return Some(condition.receiver().unwrap_or(condition).source());
    }
    is_variable(condition).then(|| condition.source())
}

fn assigned(head: Node<'_>) -> Option<&str> {
    match head.kind() {
        Kind::Send if head.is_assignment() => head.receiver().map(Node::source),
        Kind::Lvasgn | Kind::Ivasgn | Kind::Gvasgn | Kind::Cvasgn => head.name(),
        _ => None,
    }
}

/// `last_child_of_parent?`, which takes the same code for the same node.
fn is_last_child(node: Node<'_>) -> bool {
    let last = node.parent().map(|parent| parent.children().last());
    last.is_none_or(|last| last.is_some_and(|last| last.is(node) || last.same_code(node)))
}

fn report<'a>(node: Node<'a>, expressions: &[Node<'a>], position: Position, cx: &mut Cx<'a>) {
    let is_hoistable = is_hoistable(node, cx);
    let mut is_inserted = false;
    for &expression in expressions {
        let message = format!("Move `{}` out of the conditional.", expression.source());
        cx.offense_with_fix(expression, message, |fixer, cx| {
            let loses_value =
                position == AfterCondition && is_value_position(node) && has_jump(expression);
            if !is_hoistable || loses_value {
                return;
            }
            fixer.remove(removal_range(expression, cx));
            if !is_inserted {
                hoist(node, expression, position, fixer, cx);
                is_inserted = true;
            }
        });
    }
}

fn is_hoistable(node: Node<'_>, cx: &Cx<'_>) -> bool {
    if node.kind() == Kind::If && (node.is_ternary() || node.has_then()) {
        return false;
    }
    let assignment = node.parent().filter(|parent| parent.is_assignment());
    is_statement(assignment.unwrap_or(node), cx)
}

fn is_statement(node: Node<'_>, cx: &Cx<'_>) -> bool {
    use Kind::*;
    let Some(parent) = node.parent() else {
        return true;
    };
    let is_node = |it: Option<Node<'_>>| it.is_some_and(|it| it.is(node));
    match parent.kind() {
        Kwbegin | Block | Numblock | Itblock | Ensure | Begin => true,
        Def | Defs => !parent.is_endless(),
        Rescue => {
            let first = parent.resbody_branches().next();
            !first.is_some_and(|resbody| is_rescue_modifier(cx, resbody))
        }
        Resbody => !is_rescue_modifier(cx, parent),
        If => !parent.is_modifier_form() && !parent.is_ternary() && !is_node(parent.condition()),
        While | Until => !parent.is_modifier_form() && is_node(parent.body()),
        Class | Module | Sclass | When | InPattern | For => is_node(parent.body()),
        Case | CaseMatch => is_node(parent.else_branch()),
        _ => false,
    }
}

fn is_value_position(node: Node<'_>) -> bool {
    node.parent().is_some_and(|parent| {
        let is_explicit_begin = parent.kind() == Kind::Kwbegin
            || parent.kind() == Kind::Begin && parent.loc(Part::Begin).is_some();
        parent.is_assignment() || is_explicit_begin && node.is_value_used()
    })
}

/// `jump?`: what comes after it may not run.
fn has_jump(node: Node<'_>) -> bool {
    use Kind::*;
    if node.is_any(&[Return, Break, Next, Redo, Retry]) {
        return true;
    }
    let has_own_body = node.kind().is_any_block() || node.kind().is_any_def();
    !has_own_body && node.children().any(has_jump)
}

fn removal_range(expression: Node<'_>, cx: &Cx<'_>) -> Span {
    let lines = by_whole_lines_with_newline(cx, expression);
    let is_space = |c: char| c == '\0' || c.is_ascii_whitespace() || c == '\x0b';
    if cx.text(lines).trim_matches(is_space) == expression.source() {
        return lines;
    }
    let at = expression.span();
    let text = cx.source().text();
    let blank = [' ', '\t'];
    let rest = &text[at.end as usize..];
    if let Some(after) = rest.trim_start_matches(blank).strip_prefix(';') {
        let size = rest.len() - after.trim_start_matches(blank).len();
        return Span::new(at.start, at.end + size as u32);
    }
    let before = text[..at.start as usize].trim_end_matches(blank);
    if let Some(before) = before.strip_suffix(';') {
        return Span::new(before.trim_end_matches(blank).len() as u32, at.end);
    }
    let space = Space {
        side: Side::Right,
        newlines: false,
        ..Space::default()
    };
    with_surrounding_space(cx, at, space)
}

fn hoist(node: Node<'_>, expression: Node<'_>, position: Position, fixer: &mut Fixer, cx: &Cx<'_>) {
    let assignment = node.parent().filter(|parent| parent.is_assignment());
    let statement = assignment.unwrap_or(node);
    let indentation = " ".repeat(cx.column(statement.span().start) as usize);
    let code = expression.source();
    if position == BeforeCondition {
        fixer.insert_before(statement, format!("{code}\n{indentation}"));
        return;
    }
    let target = Span::new(statement.span().start, node.span().start);
    if assignment.is_some() {
        fixer.remove(target);
    }
    fixer.insert_after(node, format!("\n{indentation}{}{code}", cx.text(target)));
}
