//! Adapted from RuboCop's `lint/trailing_comma_in_attribute_declaration.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::lines::character_at;
use crate::cops::support::range_help::{Side, Space, with_surrounding_space};
use crate::plugin::{Cop, CopDef, Cx, Interests, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/TrailingCommaInAttributeDeclaration", |_config| {
        Ok(TrailingCommaInAttributeDeclaration)
    })
}

struct TrailingCommaInAttributeDeclaration;

impl Cop for TrailingCommaInAttributeDeclaration {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["attr_reader", "attr_writer", "attr_accessor", "attr"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let is_method = |it: Node<'_>| it.kind().is_any_def();
        if node.receiver().is_some() || !node.last_argument().is_some_and(is_method) {
            return;
        }
        let count = node.arguments().count();
        let Some(last) = count.checked_sub(2).and_then(|at| node.arguments().nth(at)) else {
            return;
        };
        let space = Space {
            side: Side::Right,
            ..Space::default()
        };
        let comma = character_at(cx, with_surrounding_space(cx, last, space).end);
        let message = "Avoid leaving a trailing comma in attribute declarations.";
        cx.offense_with_fix(comma, message, |fixer, _| fixer.remove(comma));
    }
}
