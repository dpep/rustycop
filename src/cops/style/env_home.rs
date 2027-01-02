//! Adapted from RuboCop's `style/env_home.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::util::sent_to;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/EnvHome", |_| Ok(EnvHome))
}

struct EnvHome;

impl Cop for EnvHome {
    fn interests(&self) -> Interests {
        Interests::new().consts(&["ENV"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let call = Some(node).filter(|it| it.is_global_const("ENV"));
        let Some(call) = call.and_then(sent_to) else {
            return;
        };
        let mut arguments = call.arguments();
        if !(call.is_method("[]") || call.is_method("fetch"))
            || arguments.next().and_then(Node::str_value) != Some("HOME")
            || call.has_block()
        {
            return;
        }
        let default = arguments.next().filter(|_| arguments.is_empty());
        if default.is_some_and(|it| it.kind() != Kind::Nil) {
            return;
        }
        cx.offense_with_fix(call, "Use `Dir.home` instead.", |fixer, _| {
            fixer.replace(call, "Dir.home");
        });
    }
}
