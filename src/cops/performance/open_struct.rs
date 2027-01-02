//! Adapted from rubocop-performance's `performance/open_struct.rb` (MIT, Copyright (c) 2012-26 Bozhidar Batsov).

use crate::cops::support::util::sent_to;
use crate::plugin::{Cop, CopDef, Cx, Interests, Node};

const MESSAGE: &str = "Consider using `Struct` over `OpenStruct` to optimize the performance.";

pub(crate) fn def() -> CopDef {
    CopDef::new("Performance/OpenStruct", |_| Ok(OpenStruct))
}

struct OpenStruct;

impl Cop for OpenStruct {
    fn interests(&self) -> Interests {
        Interests::new().consts(&["OpenStruct"])
    }

    fn on_node<'a>(&self, class: Node<'a>, cx: &mut Cx<'a>) {
        let new = sent_to(class).filter(|it| it.is_method("new"));
        if let Some(selector) = new.and_then(Node::selector)
            && class.is_global_const("OpenStruct")
        {
            cx.offense(selector, MESSAGE);
        }
    }
}
