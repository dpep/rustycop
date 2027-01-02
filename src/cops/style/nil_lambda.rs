//! Adapted from RuboCop's `style/nil_lambda.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::range_help::{
    Side, Space, by_whole_lines, by_whole_lines_with_newline, with_surrounding_space,
};
use crate::cops::support::util::{begins_its_line, is_space};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/NilLambda", |_| Ok(NilLambda))
}

struct NilLambda;

impl Cop for NilLambda {
    fn interests(&self) -> Interests {
        Interests::new().plain_blocks_of(&["lambda", "proc", "new"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(body) = node.body().filter(|body| returns_nil(*body)) else {
            return;
        };
        let is_lambda = node.is_lambda();
        if !is_lambda && (!node.is_proc() || body.is_any(&[Kind::Return, Kind::Break])) {
            return;
        }
        let message = if is_lambda {
            "Use an empty lambda instead of always returning nil."
        } else {
            "Use an empty proc instead of always returning nil."
        };
        cx.offense_with_fix(node, message, |fixer, cx| {
            if node.is_single_line() {
                let text = if node.has_braces() { "" } else { " " };
                fixer.replace(with_surrounding_space(cx, body, Space::default()), text);
            } else {
                fixer.remove(removable(body, cx));
            }
        });
    }
}

fn returns_nil(body: Node<'_>) -> bool {
    use Kind::*;
    match body.kind() {
        Nil => true,
        Return | Next | Break => {
            let mut values = body.children();
            values.next().is_some_and(|it| it.kind() == Nil) && values.next().is_none()
        }
        _ => false,
    }
}

fn removable(body: Node<'_>, cx: &Cx<'_>) -> Span {
    let lines = cx.text(by_whole_lines(cx, body));
    if lines.trim_matches(is_space) == body.source() {
        return by_whole_lines_with_newline(cx, body);
    }
    let side = if begins_its_line(cx, body) {
        Side::Right
    } else {
        Side::Left
    };
    let space = Space {
        side,
        newlines: false,
        ..Space::default()
    };
    with_surrounding_space(cx, body, space)
}
