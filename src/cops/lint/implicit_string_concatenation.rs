//! Adapted from RuboCop's `lint/implicit_string_concatenation.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::util::inspect;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/ImplicitStringConcatenation", |_config| {
        Ok(ImplicitStringConcatenation)
    })
}

struct ImplicitStringConcatenation;

impl Cop for ImplicitStringConcatenation {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Dstr])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let mut parts = node.children();
        let Some(mut left) = parts.next() else {
            return;
        };
        for right in parts {
            if is_string(left)
                && is_string(right)
                && left.last_line() == right.first_line()
                && ends_as_it_starts(left.source())
            {
                report(node, left, right, cx);
            }
            left = right;
        }
    }
}

fn is_string(node: Node<'_>) -> bool {
    node.is_any(&[Kind::Str, Kind::Dstr])
}

/// Otherwise it is a line of a longer literal.
fn ends_as_it_starts(source: &str) -> bool {
    let quote = source.chars().next();
    matches!(quote, None | Some('\'' | '"')) && source.chars().last() == quote
}

fn report<'a>(node: Node<'a>, left: Node<'a>, right: Node<'a>, cx: &mut Cx<'a>) {
    let (Some(first), Some(second)) = (display(left), display(right)) else {
        cx.hand_over("a string that isn't valid text");
        return;
    };
    let hint = match node.parent().map(Node::kind) {
        Some(Kind::Array) => {
            " Or, if they were intended to be separate array elements, separate them with a comma."
        }
        Some(Kind::Send) => {
            " Or, if they were intended to be separate method arguments, separate them with a comma."
        }
        _ => "",
    };
    let message = format!(
        "Combine {first} and {second} into a single string literal, rather than using implicit \
         string concatenation.{hint}"
    );
    cx.offense_with_fix(left.span().join(right.span()), message, |fixer, _| {
        if is_empty(left) {
            fixer.remove(left);
        } else if is_empty(right) {
            fixer.remove(right);
        } else {
            fixer.replace(Span::new(left.span().end, right.span().start), " + ");
        }
    });
}

fn is_empty(node: Node<'_>) -> bool {
    match node.kind() {
        Kind::Dstr => node.children().all(is_empty),
        _ => node.str_value() == Some(""),
    }
}

/// `display_str`
fn display(node: Node<'_>) -> Option<String> {
    if !node.source().contains('\n') {
        return Some(node.source().to_owned());
    }
    let strings = node.each_node().filter(|it| it.kind() == Kind::Str);
    let text: Option<String> = strings.map(Node::str_value).collect();
    text.map(|text| inspect(&text))
}
