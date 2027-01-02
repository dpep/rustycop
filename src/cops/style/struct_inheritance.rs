//! Adapted from RuboCop's `style/struct_inheritance.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::range_help::{
    Side, Space, by_whole_lines, by_whole_lines_with_newline, with_surrounding_space,
};
use crate::cops::support::util::is_space;
use crate::plugin::{Cop, CopDef, Cx, Fixer, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/StructInheritance", |_config| Ok(StructInheritance))
}

struct StructInheritance;

impl Cop for StructInheritance {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Class])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(parent) = node.parent_class().filter(|it| is_struct(*it)) else {
            return;
        };
        let is_constant = |it: Node<'_>| it.is_any(&[Kind::Casgn, Kind::Class, Kind::Module]);
        if node
            .body()
            .is_some_and(|body| body.each_node().any(is_constant))
        {
            return;
        }
        let (Some(keyword), Some(operator), Some(end)) = (
            node.loc(Part::Keyword),
            node.loc(Part::Operator),
            node.loc(Part::End),
        ) else {
            return;
        };
        let message = "Don't extend an instance initialized by `Struct.new`. \
                       Use a block to customize the struct.";
        cx.offense_with_fix(parent, message, |fixer, cx| {
            let keyword = spaces_around(cx, keyword, Side::Right);
            fixer.remove(keyword);
            fixer.replace(operator, "=");
            correct_parent(fixer, parent, node, end, cx);
            if is_left_operand(node) {
                fixer.insert_before(keyword, "(");
                fixer.insert_after(node.span().at_end(), ")");
            }
        });
    }
}

/// `struct_constructor?`
fn is_struct(class: Node<'_>) -> bool {
    let call = match class.kind() {
        Kind::Block => class.send_node().unwrap_or(class),
        _ => class,
    };
    call.kind() == Kind::Send
        && call.is_method("new")
        && call
            .receiver()
            .is_some_and(|it| it.is_global_const("Struct"))
}

fn spaces_around(cx: &Cx<'_>, at: Span, side: Side) -> Span {
    let space = Space {
        side,
        newlines: false,
        ..Space::default()
    };
    with_surrounding_space(cx, at, space)
}

fn correct_parent(fixer: &mut Fixer, parent: Node<'_>, class: Node<'_>, end: Span, cx: &Cx<'_>) {
    if parent.kind() == Kind::Block {
        let (Some(open), Some(close)) = (parent.loc(Part::Begin), parent.loc(Part::End)) else {
            return;
        };
        if parent.has_braces() {
            let wide = spaces_around(cx, open, Side::Right);
            let is_last_on_line = by_whole_lines(cx, wide).end == wide.end;
            match wide.end == close.start || is_last_on_line {
                true => fixer.replace(open, "do"),
                false => fixer.replace(wide, "do "),
            }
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
