//! Adapted from RuboCop's `style/struct_inheritance.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::constructor_inheritance::{
    constructed_parent, correct_to_assignment, spaces_around,
};
use crate::cops::support::range_help::{Side, by_whole_lines};
use crate::plugin::{Cop, CopDef, Cx, Fixer, Interests, Kind, Node, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/StructInheritance", |_| Ok(StructInheritance))
}

struct StructInheritance;

impl Cop for StructInheritance {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Class])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(parent) = constructed_parent(node, "Struct", "new") else {
            return;
        };
        let message = "Don't extend an instance initialized by `Struct.new`. \
                       Use a block to customize the struct.";
        cx.offense_with_fix(parent, message, |fixer, cx| {
            correct_to_assignment(fixer, node, cx, replace_opening_brace);
        });
    }
}

/// `replace_opening_brace_with_do`
fn replace_opening_brace(fixer: &mut Fixer, open: Span, close: Span, cx: &Cx<'_>) {
    let wide = spaces_around(cx, open, Side::Right);
    let is_last_on_line = by_whole_lines(cx, wide).end == wide.end;
    match wide.end == close.start || is_last_on_line {
        true => fixer.replace(open, "do"),
        false => fixer.replace(wide, "do "),
    }
}
