//! Adapted from RuboCop's `style/zero_length_predicate.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Literal, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/ZeroLengthPredicate", |_config| {
        Ok(ZeroLengthPredicate)
    })
}

struct ZeroLengthPredicate;

impl Cop for ZeroLengthPredicate {
    fn interests(&self) -> Interests {
        Interests::new().calls(&["size", "length"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(parent) = node.parent().filter(|parent| parent.kind().is_call()) else {
            return;
        };
        if is_file(parent) {
            return;
        }
        let Some(operator) = parent.method_name() else {
            return;
        };
        if operator == "zero?" {
            let is_length = parent.receiver().is_some_and(is_length) && !parent.has_arguments();
            if let Some(selector) = node.selector().filter(|_| is_length) {
                let at = Span::new(selector.start, parent.span().end);
                let message = format!("Use `empty?` instead of `{}`.", cx.text(at));
                cx.offense_with_fix(at, message, |fixer, _| fixer.replace(at, "empty?"));
            }
            return;
        }
        let Some((left, right)) = parent.receiver().zip(parent.first_argument()) else {
            return;
        };
        if parent.arguments().count() != 1 {
            return;
        }
        let number = |it: Node<'_>| match it.value() {
            Some(Literal::Int(number)) => Some(number),
            _ => None,
        };
        let (is_zero, length) = match (number(left), operator, number(right)) {
            (None, "==", Some(0)) | (None, "<", Some(1)) => (true, left),
            (Some(0), "==", None) | (Some(1), ">", None) => (true, right),
            (None, ">" | "!=", Some(0)) => (false, left),
            (Some(0), "<" | "!=", None) => (false, right),
            _ => return,
        };
        if !is_length(length) || !is_zero && node.kind() == Kind::Csend {
            return;
        }
        let name = |it: Node<'_>| match number(it) {
            Some(number) => number.to_string(),
            None => it.method_name().unwrap_or_default().to_owned(),
        };
        let bang = if is_zero { "" } else { "!" };
        let message = format!(
            "Use `{bang}empty?` instead of `{} {operator} {}`.",
            name(left),
            name(right)
        );
        cx.offense_with_fix(parent, message, |fixer, cx| {
            let dot = length.loc(Part::Dot).map_or("", |dot| cx.text(dot));
            let receiver = length.receiver().map_or("", Node::source);
            // After `&.`, RuboCop takes the comparison for the opposite one.
            let bang = if is_zero && parent.kind() == Kind::Send {
                ""
            } else {
                "!"
            };
            fixer.replace(parent, format!("{bang}{receiver}{dot}empty?"));
        });
    }
}

fn is_length(node: Node<'_>) -> bool {
    node.kind().is_call()
        && matches!(node.method_name(), Some("size" | "length"))
        && node.receiver().is_some()
        && !node.has_arguments()
}

/// `non_polymorphic_collection?`: the size of a file, which has no `empty?`.
fn is_file(comparison: Node<'_>) -> bool {
    let of_call = |it: Node<'_>| it.kind() == Kind::Send;
    let length = comparison.receiver().filter(|_| of_call(comparison));
    let Some(file) = length.filter(|it| of_call(*it)).and_then(Node::receiver) else {
        return false;
    };
    let Some(class) = file.receiver().filter(|_| of_call(file)) else {
        return false;
    };
    let is = |name| class.is_global_const(name);
    match file.method_name() {
        Some("stat") => is("File") && file.arguments().count() == 1,
        Some("open") => is("File") || is("Tempfile") || is("StringIO"),
        Some("new") => {
            let is_stat = class.kind() == Kind::Const
                && class.name() == Some("Stat")
                && class
                    .namespace()
                    .is_some_and(|it| it.is_global_const("File"));
            is_stat || is("File") || is("Tempfile") || is("StringIO")
        }
        _ => false,
    }
}
