//! Adapted from RuboCop's `lint/useless_defined.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/UselessDefined", |_| Ok(UselessDefined))
}

struct UselessDefined;

impl Cop for UselessDefined {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Defined])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let what = match node.first_argument().map(Node::kind) {
            Some(Kind::Str | Kind::Dstr) => "string",
            Some(Kind::Sym | Kind::Dsym) => "symbol",
            _ => return,
        };
        let message =
            format!("Calling `defined?` with a {what} argument will always return a truthy value.");
        cx.offense(node, message);
    }
}
