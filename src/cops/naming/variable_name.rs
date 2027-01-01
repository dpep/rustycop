//! Adapted from RuboCop's `naming/variable_name.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::configurable_formatting::{NAMING, NameFormat};
use crate::cops::support::identifiers::{ForbiddenNames, Identifiers};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Naming/VariableName", |config| {
        Ok(VariableName {
            format: NameFormat::new(config, &NAMING)?,
            allowed: Identifiers::allowed(config),
            forbidden: ForbiddenNames::new(config)?,
        })
    })
}

struct VariableName {
    format: NameFormat,
    allowed: Identifiers,
    forbidden: ForbiddenNames,
}

impl Cop for VariableName {
    fn interests(&self) -> Interests {
        use Kind::*;
        let mut kinds = vec![
            Lvasgn, Ivasgn, Cvasgn, Arg, Optarg, Restarg, Kwoptarg, Kwarg, Kwrestarg, Blockarg,
            Lvar,
        ];
        if !self.forbidden.is_empty() {
            kinds.push(Gvasgn);
        }
        Interests::new().kinds(&kinds)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(name) = node.name() else { return };
        let is_global = node.kind() == Kind::Gvasgn;
        if !is_global && self.allowed.has(name) {
            return;
        }
        let at = || node.loc(Part::Name).unwrap_or(node.span());
        if self.forbidden.has(name) {
            cx.offense(
                at(),
                format!("`{name}` is forbidden, use another name instead."),
            );
        } else if !is_global {
            let message = |style: &str| format!("Use {style} for variable names.").into();
            self.format.check(node, name, at, message, cx);
        }
    }
}
