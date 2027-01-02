//! Adapted from RuboCop's `layout/space_before_brackets.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/SpaceBeforeBrackets", |_| Ok(SpaceBeforeBrackets))
}

struct SpaceBeforeBrackets;

impl Cop for SpaceBeforeBrackets {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["[]", "[]="])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let (Some(receiver), Some(brackets)) = (node.receiver(), node.selector()) else {
            return;
        };
        let end = receiver.span().end;
        if end >= brackets.start || node.loc(Part::Dot).is_some() {
            return;
        }
        let space = Span::new(end, brackets.start);
        let message = "Remove the space before the opening brackets.";
        cx.offense_with_fix(space, message, |fixer, _| fixer.remove(space));
    }
}
