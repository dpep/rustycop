//! `class A < Struct.new(:a)` as `A = Struct.new(:a) do`, for the cops on such classes.

use super::range_help::{
    Side, Space, by_whole_lines, by_whole_lines_with_newline, with_surrounding_space,
};
use super::util::is_space;
use crate::plugin::{Cx, Fixer, Kind, Node, Part, Span};

/// The parent of a class, if it is what this call returns and the class can be assigned.
pub fn constructed_parent<'a>(class: Node<'a>, on: &str, method: &str) -> Option<Node<'a>> {
    let parent = class.parent_class()?;
    let call = match parent.kind() {
        Kind::Block => parent.send_node()?,
        _ => parent,
    };
    let is_constructor = call.kind() == Kind::Send
        && call.is_method(method)
        && call.receiver().is_some_and(|it| it.is_global_const(on));
    let is_constant = |it: Node<'_>| it.is_any(&[Kind::Casgn, Kind::Class, Kind::Module]);
    let has_constants = || {
        let body = class.body();
        body.is_some_and(|body| body.each_node().any(is_constant))
    };
    (is_constructor && !has_constants()).then_some(parent)
}

/// `open_block` replaces the `{` of a block that the parent has.
pub fn correct_to_assignment(
    fixer: &mut Fixer,
    class: Node<'_>,
    cx: &Cx<'_>,
    open_block: fn(&mut Fixer, Span, Span, &Cx<'_>),
) {
    let (Some(parent), Some(keyword), Some(operator), Some(end)) = (
        class.parent_class(),
        class.loc(Part::Keyword),
        class.loc(Part::Operator),
        class.loc(Part::End),
    ) else {
        return;
    };
    let keyword = spaces_around(cx, keyword, Side::Right);
    fixer.remove(keyword);
    fixer.replace(operator, "=");
    correct_parent(fixer, parent, class, end, cx, open_block);
    if is_left_operand(class) {
        fixer.insert_before(keyword, "(");
        fixer.insert_after(class.span().at_end(), ")");
    }
}

pub fn spaces_around(cx: &Cx<'_>, at: Span, side: Side) -> Span {
    let space = Space {
        side,
        newlines: false,
        ..Space::default()
    };
    with_surrounding_space(cx, at, space)
}

fn correct_parent(
    fixer: &mut Fixer,
    parent: Node<'_>,
    class: Node<'_>,
    end: Span,
    cx: &Cx<'_>,
    open_block: fn(&mut Fixer, Span, Span, &Cx<'_>),
) {
    if parent.kind() == Kind::Block {
        let (Some(open), Some(close)) = (parent.loc(Part::Begin), parent.loc(Part::End)) else {
            return;
        };
        if parent.has_braces() {
            open_block(fixer, open, close, cx);
        }
        fixer.remove(spaces_around(cx, close, Side::Both));
        return;
    }
    if let Some(empty) = empty_body(parent, class, end, cx) {
        fixer.remove(empty);
        if !is_statement(class) {
            add_parentheses(fixer, parent);
        }
        return;
    }
    add_parentheses(fixer, parent);
    fixer.insert_after(parent, " do");
}

/// `range_for_empty_class_body`: what to remove of a class without a body.
fn empty_body(parent: Node<'_>, class: Node<'_>, end: Span, cx: &Cx<'_>) -> Option<Span> {
    if class.body().is_some() {
        return None;
    }
    let rest = Span::new(parent.span().end, class.span().end);
    let before_end = cx.text(rest).strip_suffix("end")?;
    if before_end.chars().all(|c| is_space(c) || c == ';') {
        return Some(rest);
    }
    let line = cx.text(by_whole_lines(cx, end));
    let is_removable = !is_left_operand(class) && line.trim_matches(is_space) == "end";
    is_removable.then(|| by_whole_lines_with_newline(cx, end))
}

fn is_left_operand(class: Node<'_>) -> bool {
    use Kind::*;
    let is_class = |it: Option<Node<'_>>| it.is_some_and(|it| it.is(class));
    class.parent().is_some_and(|parent| match parent.kind() {
        Send | Csend => is_class(parent.receiver()),
        If => parent.is_ternary() && is_class(parent.condition()),
        And | Or | Irange | Erange | MatchPattern | MatchPatternP => is_class(parent.place(0)),
        _ => false,
    })
}

/// `statement?`: a call without parentheses can stand there.
fn is_statement(class: Node<'_>) -> bool {
    use Kind::*;
    let Some(parent) = class.parent() else {
        return true;
    };
    let is_class = |it: Option<Node<'_>>| it.is_some_and(|it| it.is(class));
    match parent.kind() {
        Begin | Kwbegin | Rescue | Ensure => true,
        While | Until => !is_class(parent.condition()),
        If if !parent.is_ternary() => !is_class(parent.condition()),
        Lvasgn | Ivasgn | Cvasgn | Gvasgn | Casgn | OpAsgn | OrAsgn | AndAsgn => {
            is_class(parent.rhs())
        }
        Case | CaseMatch => is_class(parent.else_branch()),
        Def | Defs if parent.is_endless() => false,
        Module | Class | Sclass | Def | Defs | Block | Numblock | Itblock | When | InPattern
        | Resbody | For => is_class(parent.body()),
        _ => false,
    }
}

/// `parenthesize_arguments`
fn add_parentheses(fixer: &mut Fixer, call: Node<'_>) {
    if call.is_parenthesized() {
        return;
    }
    let arguments = call.first_argument().zip(call.last_argument());
    if let Some(((first, last), name)) = arguments.zip(call.selector()) {
        fixer.replace(Span::new(name.end, first.span().start), "(");
        fixer.insert_after(last, ")");
    }
}
