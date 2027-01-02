//! Adapted from RuboCop's `style/it_assignment.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/ItAssignment", |_| Ok(ItAssignment))
}

struct ItAssignment;

impl Cop for ItAssignment {
    fn interests(&self) -> Interests {
        use Kind::*;
        Interests::new().kinds(&[
            Lvasgn, Arg, Optarg, Restarg, Blockarg, Kwarg, Kwoptarg, Kwrestarg,
        ])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if node.name() == Some("it")
            && let Some(name) = node.loc(Part::Name)
        {
            let message = "`it` is the default block parameter; consider another name.";
            cx.offense(name, message);
        }
    }
}
