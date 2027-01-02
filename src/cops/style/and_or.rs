//! Adapted from RuboCop's `style/and_or.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::plugin::{Cop, CopDef, Cx, Fixer, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/AndOr", |config| {
        let styles = [("always", true), ("conditionals", false)];
        Ok(AndOr {
            always: EnforcedStyle::new(config, &styles)?.chosen(),
        })
    })
}

struct AndOr {
    always: bool,
}

impl Cop for AndOr {
    fn interests(&self) -> Interests {
        use Kind::*;
        match self.always {
            true => Interests::new().kinds(&[And, Or]),
            false => Interests::new().kinds(&[If, While, WhilePost, Until, UntilPost]),
        }
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if self.always {
            check(node, cx);
        } else if let Some(condition) = node.condition() {
            for operator in condition.each_node() {
                if operator.is_any(&[Kind::And, Kind::Or]) {
                    check(operator, cx);
                }
            }
        }
    }
}

/// `process_logical_operator`
fn check<'a>(node: Node<'a>, cx: &mut Cx<'a>) {
    let (Some(operator), true) = (node.loc(Part::Operator), node.is_semantic_operator()) else {
        return;
    };
    let better = match node.kind() {
        Kind::And => "&&",
        _ => "||",
    };
    let message = format!("Use `{better}` instead of `{}`.", cx.text(operator));
    cx.offense_with_fix(operator, message, |fixer, _| {
        for operand in node.children() {
            correct_operand(fixer, operand);
        }
        fixer.replace(operator, better);
        let right = node.rhs().filter(|right| right.kind() == Kind::Or);
        let is_in_and = node.parent().is_some_and(|it| it.kind() == Kind::And);
        if node.kind() == Kind::Or && is_in_and {
            fixer.wrap(node, "(", ")");
        } else if let Some(right) = right.filter(|_| node.kind() == Kind::And) {
            fixer.wrap(right, "(", ")");
        }
    });
}

fn correct_operand(fixer: &mut Fixer, node: Node<'_>) {
    use Kind::*;
    let node = node.send_node().unwrap_or(node);
    match node.kind() {
        Send | Csend | Super => correct_call(fixer, node),
        Return | Next | Break | Yield | MatchPattern | MatchPatternP | Irange | Erange
        | Defined => wrap(fixer, node),
        _ if node.is_assignment() || node.is_ternary() => wrap(fixer, node),
        _ => {}
    }
}

/// `correct_send`
fn correct_call(fixer: &mut Fixer, node: Node<'_>) {
    if node.is_method("!") {
        let receiver = node.receiver().map(|it| it.send_node().unwrap_or(it));
        if node.is_prefix_not() {
            wrap(fixer, node);
        } else if let Some(receiver) = receiver.filter(|it| is_call_or_super(*it)) {
            correct_call(fixer, receiver);
        }
        return;
    }
    if node.is_setter_method() {
        if let Some((receiver, value)) = node.receiver().zip(node.last_argument()) {
            fixer.insert_before(receiver, "(");
            fixer.insert_after(value, ")");
        }
        return;
    }
    let is_operator = node.is_operator_method();
    if node.is_comparison_method() || !node.is_method("[]") && node.is_dot() && is_operator {
        wrap(fixer, node.block_node().unwrap_or(node));
        return;
    }
    correct_block_receiver(fixer, node);
    let is_operation = is_operator && node.loc(Part::Dot).is_none();
    if is_operation || node.is_parenthesized() {
        return;
    }
    if let Some((name, last)) = node.selector().zip(node.last_argument()) {
        let length = u32::from(!has_character_literal(node.source()));
        let space = Span::new(name.end, name.end + length);
        fixer.remove(space);
        fixer.insert_before(space, "(");
        fixer.insert_after(last, ")");
    }
}

fn is_call_or_super(node: Node<'_>) -> bool {
    node.kind().is_call() || node.kind() == Kind::Super
}

fn correct_block_receiver(fixer: &mut Fixer, node: Node<'_>) {
    let mut receiver = node.receiver();
    while let Some(call) = receiver.filter(|it| it.kind().is_call()) {
        receiver = call.receiver();
    }
    if let Some(block) = receiver.filter(|it| it.kind().is_any_block()) {
        correct_operand(fixer, block);
    }
}

/// `correct_other`
fn wrap(fixer: &mut Fixer, node: Node<'_>) {
    let is_last = || node.right_sibling().is_none() && node.parent().is_some();
    let is_bare = node.slots().next().is_none();
    if !node.is_parenthesized() && !(is_bare && is_last()) {
        fixer.wrap(node, "(", ")");
    }
}

/// Like RuboCop, takes any `?` before a character for one: `/\?\S/`.
fn has_character_literal(code: &str) -> bool {
    let mut marks = code.match_indices('?');
    marks.any(|(at, _)| {
        let next = code[at + 1..].chars().next();
        next.is_some_and(|next| !crate::cops::support::util::is_space(next))
    })
}
