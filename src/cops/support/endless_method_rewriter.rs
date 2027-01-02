//! `def a = b` as a method with an `end`: RuboCop's `EndlessMethodRewriter`.

use super::util::is_space;
use crate::plugin::{CopConfig, Cx, Fixer, Node, Part, Span, Value};

/// The width of a level for the new body.
#[derive(Clone, Copy, Debug)]
pub struct EndlessMethodRewriter(u32);

impl EndlessMethodRewriter {
    pub fn new(config: &CopConfig) -> Self {
        let layout = config.for_cop("Layout/IndentationWidth");
        let width = config.get("IndentationWidth").filter(|w| w.is_truthy());
        let width = width.or(layout.get("Width")).and_then(Value::as_int);
        Self(width.unwrap_or(2) as u32)
    }

    pub fn correct_to_multiline(self, fixer: &mut Fixer, node: Node<'_>, cx: &Cx<'_>) {
        let (Some(name), Some(body)) = (node.method_name(), node.body()) else {
            return;
        };
        let on = receiver(node, cx);
        let parameters = node.args().filter(|args| args.first_child().is_some());
        let parameters = parameters.map_or("", Node::source);
        let column = cx.column(node.span().start);
        let code = format!(
            "def {on}{name}{parameters}\n{}{}\n{}end",
            indent(column + self.0),
            body.source(),
            indent(column),
        );
        fixer.replace(node, code);
    }
}

/// `a.` in `def a.b`
pub fn receiver<'a>(node: Node<'_>, cx: &Cx<'a>) -> &'a str {
    match (
        node.receiver(),
        node.loc(Part::Keyword),
        node.loc(Part::Name),
    ) {
        (Some(_), Some(keyword), Some(name)) => cx
            .text(Span::new(keyword.end, name.start))
            .trim_start_matches(is_space),
        _ => "",
    }
}

pub fn indent(column: u32) -> String {
    " ".repeat(column as usize)
}
