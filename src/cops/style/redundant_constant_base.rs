//! Adapted from RuboCop's `style/redundant_constant_base.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Value};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/RedundantConstantBase", |config| {
        let resolution = config.for_cop("Lint/ConstantResolution");
        Ok(RedundantConstantBase {
            wants_bases: resolution.get("Enabled").is_some_and(Value::is_truthy),
        })
    })
}

struct RedundantConstantBase {
    wants_bases: bool,
}

/// `bad?`. With `AllCops/UseProjectIndex`, where the cop says more, a project is RuboCop's.
impl Cop for RedundantConstantBase {
    fn interests(&self) -> Interests {
        match self.wants_bases {
            true => Interests::new(),
            false => Interests::new().kinds(&[Kind::Cbase]),
        }
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let is_nested = node.ancestors().any(|it| match it.kind() {
            Kind::Module => true,
            Kind::Class => !it.parent_class().is_some_and(|it| it.contains(node)),
            _ => false,
        });
        if !is_nested {
            cx.offense_with_fix(node, "Remove redundant `::`.", |fixer, _| {
                fixer.remove(node)
            });
        }
    }
}
