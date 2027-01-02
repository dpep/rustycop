//! Adapted from RuboCop's `lint/rescue_exception.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/RescueException", |_config| Ok(RescueException))
}

struct RescueException;

impl Cop for RescueException {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Resbody])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let is_exception = |it: Node<'_>| it.const_name().is_some_and(|name| name == "Exception");
        if node.exceptions().any(is_exception) {
            let message = "Avoid rescuing the `Exception` class. \
                Perhaps you meant to rescue `StandardError`?";
            cx.offense(node, message);
        }
    }
}
