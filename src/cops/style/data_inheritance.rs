//! Adapted from RuboCop's `style/data_inheritance.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::constructor_inheritance::{constructed_parent, correct_to_assignment};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/DataInheritance", |_| Ok(DataInheritance)).min_ruby(3, 2)
}

struct DataInheritance;

impl Cop for DataInheritance {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Class])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(parent) = constructed_parent(node, "Data", "define") else {
            return;
        };
        let message = "Don't extend an instance initialized by `Data.define`. \
                       Use a block to customize the class.";
        cx.offense_with_fix(parent, message, |fixer, cx| {
            correct_to_assignment(fixer, node, cx, |fixer, open, _, _| {
                fixer.replace(open, "do");
            });
        });
    }
}
