//! Adapted from RuboCop's `lint/ambiguous_operator_precedence.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/AmbiguousOperatorPrecedence", |_| {
        Ok(AmbiguousOperatorPrecedence)
    })
}

struct AmbiguousOperatorPrecedence;

/// Operators that are methods, those that bind closest first.
const PRECEDENCE: [&[&str]; 6] = [
    &["**"],
    &["*", "/", "%"],
    &["+", "-"],
    &["<<", ">>"],
    &["&"],
    &["|", "^"],
];

impl Cop for AmbiguousOperatorPrecedence {
    fn interests(&self) -> Interests {
        Interests::new()
            .kinds(&[Kind::And])
            .sends(&PRECEDENCE.concat())
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(parent) = node.parent() else {
            return;
        };
        let is_ambiguous = match node.kind() {
            Kind::And => parent.kind() == Kind::Or,
            _ => {
                precedence(parent).is_some_and(|outer| Some(outer) > precedence(node))
                    && !node.is_parenthesized()
                    && node.loc(Part::Dot).is_none()
            }
        };
        if is_ambiguous {
            let message = "Wrap expressions with varying precedence with parentheses to avoid \
                           ambiguity.";
            cx.offense_with_fix(node, message, |fixer, _| fixer.wrap(node, "(", ")"));
        }
    }
}

fn precedence(node: Node<'_>) -> Option<usize> {
    let name = match node.kind() {
        Kind::Send => node.method_name()?,
        Kind::And | Kind::Or => return node.is_logical_operator().then_some(PRECEDENCE.len()),
        _ => return None,
    };
    let has_name = |operators: &&[&str]| operators.contains(&name);
    PRECEDENCE.iter().position(has_name)
}
