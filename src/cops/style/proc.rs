//! Adapted from RuboCop's `style/proc.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/Proc", |_config| Ok(Proc))
}

struct Proc;

impl Cop for Proc {
    fn interests(&self) -> Interests {
        Interests::new().blocks_of(&["new"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(call) = node.send_node().filter(|call| call.kind() == Kind::Send) else {
            return;
        };
        let is_proc = call.receiver().is_some_and(|it| it.is_global_const("Proc"));
        if is_proc && !call.has_arguments() {
            cx.offense_with_fix(call, "Use `proc` instead of `Proc.new`.", |fixer, _| {
                fixer.replace(call, "proc");
            });
        }
    }
}
