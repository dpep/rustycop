//! Adapted from RuboCop's `lint/flip_flop.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/FlipFlop", |_config| Ok(FlipFlop))
}

struct FlipFlop;

impl Cop for FlipFlop {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Iflipflop, Kind::Eflipflop])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        cx.offense(node, "Avoid the use of flip-flop operators.");
    }
}
