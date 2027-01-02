//! Adapted from rubocop-performance's `performance/size.rb` (MIT, Copyright (c) 2012-26 Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Pattern};

pub(crate) fn def() -> CopDef {
    CopDef::new("Performance/Size", |_| Ok(Size))
}

static COUNT: Pattern = Pattern::new(
    "(call {
       array hash (call _ {:to_a :to_h}) (send (const nil? {:Array :Hash}) :[] _)
       (send nil? {:Array :Hash} _)
     } :count)",
);

struct Size;

impl Cop for Size {
    fn interests(&self) -> Interests {
        Interests::new().calls(&["count"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if node.parent().is_some_and(|it| it.kind() == Kind::Block) || !COUNT.matches(node) {
            return;
        }
        if let Some(selector) = node.selector() {
            let message = "Use `size` instead of `count`.";
            cx.offense_with_fix(selector, message, |fixer, _| {
                fixer.replace(selector, "size")
            });
        }
    }
}
