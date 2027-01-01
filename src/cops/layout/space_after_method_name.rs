//! Adapted from RuboCop's `layout/space_after_method_name.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/SpaceAfterMethodName", |_config| {
        Ok(SpaceAfterMethodName)
    })
}

struct SpaceAfterMethodName;

impl Cop for SpaceAfterMethodName {
    fn interests(&self) -> Interests {
        Interests::new().kinds(Kind::ANY_DEF)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(args) = node.args().filter(|args| args.loc_is(Part::Begin, "(")) else {
            return;
        };
        let start = args.span().start;
        if !cx.source().text()[..start as usize].ends_with(' ') {
            return;
        }
        let space = Span::new(start - 1, start);
        let message = "Do not put a space between a method name and the opening parenthesis.";
        cx.offense_with_fix(space, message, |fixer, _| fixer.remove(space));
    }
}
