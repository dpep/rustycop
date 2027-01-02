//! Adapted from rubocop-performance's `performance/redundant_string_chars.rb` (MIT, Copyright (c) 2012-26 Bozhidar Batsov).

use crate::cops::support::range_help::from_selector;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Performance/RedundantStringChars", |_| {
        Ok(RedundantStringChars)
    })
}

struct RedundantStringChars;

impl Cop for RedundantStringChars {
    fn interests(&self) -> Interests {
        Interests::new().sends(&[
            "[]", "slice", "first", "last", "take", "length", "size", "empty?",
        ])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let is_chars = |it: &Node<'_>| {
            it.kind() == Kind::Send
                && it.is_method("chars")
                && it.receiver().is_some()
                && !it.has_arguments()
        };
        let Some(chars) = node.receiver().filter(is_chars) else {
            return;
        };
        let arguments: Vec<Node<'_>> = node.arguments().collect();
        let name = node.method_name().unwrap_or_default();
        if arguments.len() == 2 || name == "last" && !arguments.is_empty() {
            return;
        }
        let Some(good) = good_method(name, &arguments) else {
            return cx.hand_over("RuboCop fails on a `take` without an argument");
        };
        let listed = sources(&arguments);
        let bad = match name {
            "[]" => format!("chars[{listed}]"),
            _ if arguments.is_empty() => format!("chars.{name}"),
            _ => format!("chars.{name}({listed})"),
        };
        let (Some(at), Some(dot)) = (from_selector(chars, node), chars.loc(Part::Dot)) else {
            return;
        };
        let message = format!("Use `{good}` instead of `{bad}`.");
        cx.offense_with_fix(at, message, |fixer, _| {
            fixer.replace(Span::new(dot.start, node.span().end), good);
        });
    }
}

fn good_method(name: &str, arguments: &[Node<'_>]) -> Option<String> {
    let first = arguments.first();
    let is_range = first.is_some_and(|it| it.is_any(&[Kind::Irange, Kind::Erange]));
    let up_to = |end: &Node<'_>| format!("[0...{}].chars", end.source());
    Some(match (name, first) {
        ("slice", _) => format!("[{}].chars", sources(arguments)),
        ("[]" | "first", _) if is_range => format!("[{}].chars", sources(arguments)),
        ("[]", Some(index)) => format!("[{}]", index.source()),
        ("first" | "take", Some(count)) => up_to(count),
        ("[]" | "first", None) => "[0]".to_owned(),
        ("take", None) => return None,
        ("last", _) => "[-1]".to_owned(),
        _ => format!(".{name}"),
    })
}

fn sources(nodes: &[Node<'_>]) -> String {
    let sources: Vec<&str> = nodes.iter().map(|it| it.source()).collect();
    sources.join(", ")
}
