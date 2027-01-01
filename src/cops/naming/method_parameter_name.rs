//! Adapted from RuboCop's `naming/method_parameter_name.rb` and
//! `mixin/uncommunicative_name.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::uncommunicative_name::UncommunicativeName;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Naming/MethodParameterName", |config| {
        UncommunicativeName::new(config).map(MethodParameterName)
    })
}

struct MethodParameterName(UncommunicativeName);

impl Cop for MethodParameterName {
    fn interests(&self) -> Interests {
        Interests::new().kinds(Kind::ANY_DEF)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        self.0.check(node, ["method", "Method"], cx);
    }
}
