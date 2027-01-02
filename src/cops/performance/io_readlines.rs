//! Adapted from rubocop-performance's `performance/io_readlines.rb` (MIT, Copyright (c) 2012-26 Bozhidar Batsov).

use crate::cops::support::util::ENUMERABLE;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Performance/IoReadlines", |_| Ok(IoReadlines))
}

struct IoReadlines;

impl Cop for IoReadlines {
    fn interests(&self) -> Interests {
        Interests::new().sends(&ENUMERABLE)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let is_readlines = |it: &Node<'_>| it.kind() == Kind::Send && it.is_method("readlines");
        let Some(readlines) = node.receiver().filter(is_readlines) else {
            return;
        };
        let io = readlines.receiver();
        if io.is_some_and(|it| it.kind() == Kind::Const)
            && (node.has_arguments() || !io.is_some_and(|it| matches!(it.source(), "IO" | "File")))
        {
            return;
        }
        let (Some(start), Some(end), Some(name)) =
            (readlines.selector(), node.selector(), node.method_name())
        else {
            return;
        };
        let good = match name {
            "each" => "each_line".to_owned(),
            _ => format!("each_line.{name}"),
        };
        let message = format!("Use `{good}` instead of `readlines.{name}`.");
        cx.offense_with_fix(Span::new(start.start, end.end), message, |fixer, _| {
            if io.is_none_or(|it| it.kind() == Kind::Const) {
                return;
            }
            let arguments: Vec<&str> = readlines.arguments().map(Node::source).collect();
            let each_line = match arguments.is_empty() {
                true => "each_line".to_owned(),
                false => format!("each_line({})", arguments.join(", ")),
            };
            let end = match node.loc(Part::Dot).filter(|_| name != "each") {
                Some(dot) => dot.start,
                None => node.span().end,
            };
            fixer.replace(Span::new(start.start, end), each_line);
        });
    }
}
