//! Adapted from RuboCop's `style/optional_boolean_parameter.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::allowed_methods::AllowedMethods;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/OptionalBooleanParameter", |config| {
        let allowed = AllowedMethods::new(config);
        Ok(OptionalBooleanParameter { allowed })
    })
}

struct OptionalBooleanParameter {
    allowed: AllowedMethods,
}

impl Cop for OptionalBooleanParameter {
    fn interests(&self) -> Interests {
        Interests::new().kinds(Kind::ANY_DEF)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let is_allowed = || {
            node.method_name()
                .is_some_and(|name| self.allowed.allow(name))
        };
        let args = node.args().into_iter().flat_map(Node::children);
        for arg in args.filter(|arg| arg.kind() == Kind::Optarg) {
            let (Some(name), Some(default)) = (arg.name(), arg.default_value()) else {
                continue;
            };
            if default.is_any(&[Kind::True, Kind::False]) && !is_allowed() {
                let message = format!(
                    "Prefer keyword arguments for arguments with a boolean default value; \
                     use `{name}: {}` instead of `{}`.",
                    default.source(),
                    arg.source()
                );
                cx.offense(arg, message);
            }
        }
    }
}
