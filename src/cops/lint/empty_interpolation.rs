//! Adapted from RuboCop's `lint/empty_interpolation.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/EmptyInterpolation", |_| Ok(EmptyInterpolation))
}

struct EmptyInterpolation;

impl Cop for EmptyInterpolation {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Dstr, Kind::Xstr, Kind::Dsym, Kind::Regexp])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        for part in node.children().filter(|part| part.kind() == Kind::Begin) {
            let is_empty =
                |child: Node<'_>| child.kind() == Kind::Nil || child.str_value() == Some("");
            let in_list = |array: Node<'_>| array.kind() == Kind::Array;
            let list = part.ancestors().find(|parent| in_list(*parent));
            if part.children().all(is_empty) && !list.is_some_and(Node::is_percent_literal) {
                cx.offense_with_fix(part, "Empty interpolation detected.", |fixer, _| {
                    fixer.remove(part);
                });
            }
        }
    }
}
