//! RuboCop's `IfThenCorrector`.

use crate::plugin::{Cx, Node};

/// An `if` on several lines instead of the one in the code, whose branches are indented by
/// `width`.
pub fn on_several_lines(node: Node<'_>, width: usize, cx: &Cx<'_>) -> String {
    let indentation = " ".repeat(cx.column(node.span().start) as usize);
    with_indentation(node, &indentation, &" ".repeat(width))
}

fn with_indentation(node: Node<'_>, indentation: &str, more: &str) -> String {
    let keyword = node.keyword().unwrap_or_default();
    let condition = node.condition().map_or("", Node::source);
    let branch = node.if_branch().map_or("nil", Node::source);
    let before = if node.is_elsif() { indentation } else { "" };
    let rest = match node.else_branch() {
        None => "end".to_owned(),
        Some(other) if other.is_elsif() => with_indentation(other, indentation, more),
        Some(other) => format!(
            "{indentation}else\n{indentation}{more}{}\n{indentation}end",
            other.source()
        ),
    };
    format!("{before}{keyword} {condition}\n{indentation}{more}{branch}\n{rest}")
}
