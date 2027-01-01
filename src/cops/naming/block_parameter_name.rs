//! Adapted from RuboCop's `naming/block_parameter_name.rb` and
//! `mixin/uncommunicative_name.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::uncommunicative_name::UncommunicativeName;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Naming/BlockParameterName", |config| {
        UncommunicativeName::new(config).map(BlockParameterName)
    })
}

struct BlockParameterName(UncommunicativeName);

impl Cop for BlockParameterName {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Block])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        self.0.check(node, ["block", "Block"], cx);
    }
}
