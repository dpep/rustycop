//! Adapted from RuboCop's `style/array_intersect_with_single_element.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::util::{inspect, inspect_symbol};
use crate::plugin::{Children, Cop, CopDef, Cx, Interests, Kind, Literal, Node, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/ArrayIntersectWithSingleElement", |_| {
        Ok(ArrayIntersectWithSingleElement)
    })
}

struct ArrayIntersectWithSingleElement;

impl Cop for ArrayIntersectWithSingleElement {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["intersect?"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let only = |mut nodes: Children<'a>| nodes.next().filter(|_| nodes.is_empty());
        let array = only(node.arguments()).filter(|it| it.kind() == Kind::Array);
        let Some((array, element)) = array.and_then(|it| Some((it, only(it.children())?))) else {
            return;
        };
        let Some(name) = node.selector().filter(|_| element.kind() != Kind::Splat) else {
            return;
        };
        let code = match element.value() {
            _ if !array.is_percent_literal() => element.source().to_owned(),
            Some(Literal::Str(text)) if element.kind() == Kind::Sym => inspect_symbol(text),
            Some(Literal::Str(text)) => inspect(text),
            None if let Some(text) = interpolated_text(element) => inspect(&text),
            _ => {
                cx.hand_over("an element of a `%` array that isn't plain text");
                return;
            }
        };
        let message = "Use `include?(element)` instead of `intersect?([element])`.";
        let at = Span::new(name.start, node.span().end);
        cx.offense_with_fix(at, message, |fixer, _| {
            fixer.replace(name, "include?");
            fixer.replace(array, code);
        });
    }
}

/// `value` of a `dstr`, which has its interpolations as written.
fn interpolated_text(element: Node<'_>) -> Option<String> {
    let part = |it: Node<'_>| match it.kind() {
        Kind::Str => it.str_value().map(str::to_owned),
        _ => Some(it.source().to_owned()),
    };
    let parts = element.children().filter(|_| element.kind() == Kind::Dstr);
    let parts: Vec<String> = parts.map(part).collect::<Option<_>>()?;
    (!parts.is_empty()).then(|| parts.concat())
}
