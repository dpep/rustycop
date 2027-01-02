//! Adapted from RuboCop's `lint/empty_class.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/EmptyClass", |config| {
        Ok(EmptyClass {
            allows_comments: config.is_on("AllowComments"),
        })
    })
}

struct EmptyClass {
    allows_comments: bool,
}

impl Cop for EmptyClass {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Class, Kind::Sclass])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let mut lines = node.first_line()..=node.last_line();
        if node.body().is_some()
            || node.parent_class().is_some()
            || self.allows_comments && lines.any(|line| cx.comment_on_line(line).is_some())
        {
            return;
        }
        let message = match node.kind() {
            Kind::Class => "Empty class detected.",
            _ => "Empty metaclass detected.",
        };
        cx.offense(node, message);
    }
}
