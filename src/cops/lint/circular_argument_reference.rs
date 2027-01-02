//! Adapted from RuboCop's `lint/circular_argument_reference.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/CircularArgumentReference", |_config| {
        Ok(CircularArgumentReference)
    })
}

struct CircularArgumentReference;

impl Cop for CircularArgumentReference {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Optarg, Kind::Kwoptarg])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let (Some(name), Some(mut value)) = (node.name(), node.default_value()) else {
            return;
        };
        let mut names = vec![name];
        while value.kind() == Kind::Lvasgn {
            names.extend(value.name());
            let Some(next) = value.rhs() else {
                return;
            };
            value = next;
        }
        let is_known = value.name().is_some_and(|name| names.contains(&name));
        if value.kind() == Kind::Lvar && is_known {
            cx.offense(value, format!("Circular argument reference - `{name}`."));
        }
    }
}
