//! Adapted from RuboCop's `naming/constant_name.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::parentheses::inside_parentheses;
use crate::plugin::{ConfigError, Cop, CopDef, Cx, Interests, Kind, Node, Part, RubyRegex};

pub(crate) fn def() -> CopDef {
    CopDef::new("Naming/ConstantName", |_config| {
        let screaming = RubyRegex::new("^[[:digit:][:upper:]_]+$").map_err(ConfigError)?;
        Ok(ConstantName { screaming })
    })
}

struct ConstantName {
    screaming: RubyRegex,
}

impl Cop for ConstantName {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Casgn])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let value = match node.parent().filter(|parent| parent.kind() == Kind::OrAsgn) {
            Some(assignment) => assignment.rhs(),
            None => node.rhs(),
        };
        let is_screaming = |name: &str| {
            name.bytes()
                .all(|byte| matches!(byte, b'A'..=b'Z' | b'0'..=b'9' | b'_'))
                || self.screaming.is_match(name)
        };
        if value.is_some_and(is_allowed) || node.name().is_none_or(is_screaming) {
            return;
        }
        if let Some(name) = node.loc(Part::Name) {
            cx.offense(name, "Use SCREAMING_SNAKE_CASE for constants.");
        }
    }
}

/// The value may be a class, or something like one.
fn is_allowed(value: Node<'_>) -> bool {
    match value.kind() {
        Kind::Block | Kind::Const | Kind::Casgn => true,
        Kind::Send => !value.receiver().is_some_and(|receiver| {
            receiver.is_literal() || inside_parentheses(receiver).is_some_and(Node::is_literal)
        }),
        Kind::If => {
            let mut branches = value.branches().into_iter().flatten();
            branches.any(|branch| branch.kind() == Kind::Const)
        }
        _ => false,
    }
}
