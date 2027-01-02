//! Adapted from RuboCop's `style/open_struct_use.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/OpenStructUse", |_| Ok(OpenStructUse))
}

struct OpenStructUse;

impl Cop for OpenStructUse {
    fn interests(&self) -> Interests {
        Interests::new().consts(&["OpenStruct"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let is_defined = |it: Node<'_>| {
            it.is_any(&[Kind::Class, Kind::Module])
                && it.identifier().is_some_and(|name| name.is(node))
        };
        if node.is_global_const("OpenStruct") && !node.parent().is_some_and(is_defined) {
            let message =
                "Avoid using `OpenStruct`; use `Struct`, `Hash`, a class or test doubles instead.";
            cx.offense(node, message);
        }
    }
}
