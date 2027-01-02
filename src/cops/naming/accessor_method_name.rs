//! Adapted from RuboCop's `naming/accessor_method_name.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Naming/AccessorMethodName", |_config| {
        Ok(AccessorMethodName)
    })
}

struct AccessorMethodName;

impl Cop for AccessorMethodName {
    fn interests(&self) -> Interests {
        Interests::new().kinds(Kind::ANY_DEF)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let name = node.name().unwrap_or_default();
        let first = node.first_argument();
        let message = if name.starts_with("get_") && first.is_none() {
            "Do not prefix reader method names with `get_`."
        } else if name.starts_with("set_")
            && first.is_some_and(|it| it.kind() == Kind::Arg && it.right_sibling().is_none())
        {
            "Do not prefix writer method names with `set_`."
        } else {
            return;
        };
        if let Some(at) = node.loc(Part::Name)
            && !name.ends_with(['!', '?', '='])
        {
            cx.offense(at, message);
        }
    }
}
