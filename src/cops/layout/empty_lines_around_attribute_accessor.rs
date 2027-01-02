//! Adapted from RuboCop's `layout/empty_lines_around_attribute_accessor.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::allowed_methods::AllowedMethods;
use crate::cops::support::directive_comment::enables;
use crate::cops::support::range_help::by_whole_lines;
use crate::cops::support::source_lines::{code_line, is_blank};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Slot, Value};

const ACCESSORS: [&str; 4] = ["attr_reader", "attr_writer", "attr_accessor", "attr"];

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/EmptyLinesAroundAttributeAccessor", |config| {
        let alias = config.get("AllowAliasSyntax");
        Ok(EmptyLinesAroundAttributeAccessor {
            allows_alias: !matches!(alias, Some(Value::Bool(false) | Value::Null)),
            allowed: AllowedMethods::new(config),
        })
    })
}

struct EmptyLinesAroundAttributeAccessor {
    allows_alias: bool,
    allowed: AllowedMethods,
}

impl Cop for EmptyLinesAroundAttributeAccessor {
    fn interests(&self) -> Interests {
        Interests::new().sends(&ACCESSORS)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let line = node.last_line() + 1;
        let is_empty = |line| code_line(cx, line).is_none_or(is_blank);
        if !is_accessor(node) || is_empty(line) {
            return;
        }
        let comment = cx.comment_on_line(line).filter(|it| enables(it, cx));
        if comment.is_some() && is_empty(line + 1) {
            return;
        }
        let Some(parent) = node.parent() else {
            return cx.hand_over("RuboCop raises on an accessor that is all the code");
        };
        let next = node
            .sibling_index()
            .and_then(|index| parent.slots().nth(index + 1));
        let Some(Slot::Node(next)) = next.filter(|_| parent.kind() != Kind::If) else {
            return;
        };
        if !next.has_span() {
            return cx.hand_over("RuboCop raises on an accessor with a block");
        }
        if next.first_line() == node.last_line() || self.may_follow(next) {
            return;
        }
        let message = "Add an empty line after attribute accessor.";
        cx.offense_with_fix(node, message, |fixer, cx| {
            let at = comment.map_or_else(|| by_whole_lines(cx, node), |comment| comment.span);
            fixer.insert_after(at, "\n");
        });
    }
}

impl EmptyLinesAroundAttributeAccessor {
    fn may_follow(&self, next: Node<'_>) -> bool {
        let name = next.method_name().unwrap_or_default();
        next.kind() == Kind::Alias && self.allows_alias
            || next.kind() == Kind::Send && (is_accessor(next) || self.allowed.allow(name))
    }
}

/// `attribute_accessor?`, of a `send`.
fn is_accessor(node: Node<'_>) -> bool {
    let is_named_so = |name| ACCESSORS.contains(&name);
    node.receiver().is_none() && node.has_arguments() && node.method_name().is_some_and(is_named_so)
}
