//! Adapted from RuboCop's `layout/empty_lines_after_module_inclusion.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::directive_comment::enables;
use crate::cops::support::heredoc;
use crate::cops::support::source_lines::{code_line, is_blank};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Slot};

const INCLUSIONS: [&str; 3] = ["include", "extend", "prepend"];

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/EmptyLinesAfterModuleInclusion", |_| {
        Ok(EmptyLinesAfterModuleInclusion)
    })
}

struct EmptyLinesAfterModuleInclusion;

impl Cop for EmptyLinesAfterModuleInclusion {
    fn interests(&self) -> Interests {
        Interests::new().sends(&INCLUSIONS)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        use Kind::*;
        if node.receiver().is_some() || !node.has_arguments() {
            return;
        }
        let parent = node.parent();
        if parent.is_some_and(|it| it.is_any(&[Send, Block, Numblock, Itblock, Array])) {
            return;
        }
        let line = last_line_with_heredocs(node, cx);
        let is_empty = |line| code_line(cx, line).is_none_or(is_blank);
        let directive = cx
            .comment_on_line(line + 1)
            .filter(|comment| enables(comment, cx));
        if is_empty(line + 1) || directive.is_some() && is_empty(line + 2) {
            return;
        }
        let Some(parent) = parent else {
            cx.hand_over("RuboCop fails on a module inclusion that is all the code there is");
            return;
        };
        if parent.is_any(&[If, Rescue, Ensure, And, Or]) {
            return;
        }
        match node.node_after() {
            Some(next) if !is_inclusion(next) => {}
            Some(_) => return,
            None => {
                let index = node.sibling_index().unwrap_or_default();
                if let Some(Slot::Name(_)) = parent.slots().nth(index + 1) {
                    cx.hand_over("RuboCop fails on `&.` after a module inclusion");
                }
                return;
            }
        }
        let message = "Add an empty line after module inclusion.";
        cx.offense_with_fix(node, message, |fixer, cx| {
            let above = directive.map_or(cx.source().line_span(line), |comment| comment.span);
            fixer.insert_after(above, "\n");
        });
    }
}

fn last_line_with_heredocs(node: Node<'_>, cx: &Cx<'_>) -> u32 {
    let line = node.last_line();
    let ends = heredoc::all(cx).filter(|it| it.first_line() == line);
    let ends = ends.filter_map(|it| it.loc(Part::HeredocEnd));
    ends.map(|end| cx.line(end.start)).fold(line, u32::max)
}

/// `allowed_method?`
fn is_inclusion(node: Node<'_>) -> bool {
    let node = match node.body() {
        Some(body) if node.is_modifier_form() => body,
        _ => node,
    };
    node.kind() == Kind::Send && INCLUSIONS.iter().any(|name| node.is_method(name))
}
