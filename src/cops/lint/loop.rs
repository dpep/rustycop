//! Adapted from RuboCop's `lint/loop.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::alignment::Alignment;
use crate::cops::support::range_help::{Side, Space, with_surrounding_space};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/Loop", |config| {
        let alignment = Alignment::new(config);
        Ok(Loop { alignment })
    })
}

struct Loop {
    alignment: Alignment,
}

impl Cop for Loop {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::WhilePost, Kind::UntilPost])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let (Some(keyword), Some(body)) = (node.loc(Part::Keyword), node.body()) else {
            return;
        };
        let (Some(begin), Some(end)) = (body.loc(Part::Begin), body.loc(Part::End)) else {
            return;
        };
        let message = "Use `Kernel#loop` with `break` rather than `begin/end/until`(or `while`).";
        cx.offense_with_fix(keyword, message, |fixer, cx| {
            fixer.replace(begin, "loop do");
            fixer.remove(Span::new(end.end, node.span().end));
            let word = if node.kind() == Kind::WhilePost {
                "unless"
            } else {
                "if"
            };
            let condition = node.condition().map_or("", Node::source);
            let indent = " ".repeat(cx.column(node.span().start) as usize);
            let line = format!("break {word} {condition}\n{indent}");
            if body.is_single_line() {
                let space = Space {
                    side: Side::Left,
                    newlines: false,
                    ..Space::default()
                };
                let space = Span::new(with_surrounding_space(cx, end, space).start, end.start);
                let inside = self.alignment.indentation(node, cx);
                fixer.replace(space, format!("\n{inside}{line}"));
            } else {
                fixer.insert_before(end, line);
            }
        });
    }
}
