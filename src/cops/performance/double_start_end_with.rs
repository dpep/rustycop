//! Adapted from rubocop-performance's `performance/double_start_end_with.rb` (MIT, Copyright (c) 2012-26 Bozhidar Batsov).

use crate::cops::support::util::is_pure;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Performance/DoubleStartEndWith", |config| {
        Ok(DoubleStartEndWith {
            has_active_support: config.is_on("IncludeActiveSupportAliases"),
        })
    })
}

struct DoubleStartEndWith {
    has_active_support: bool,
}

impl Cop for DoubleStartEndWith {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Or, Kind::And])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let (Some(first), Some(second)) = (node.lhs(), node.rhs()) else {
            return;
        };
        let (first, second) = match node.kind() {
            Kind::Or => (Some(first), Some(second)),
            _ => (negated(first), negated(second)),
        };
        let (Some(first), Some(second)) = (
            first.filter(|it| it.kind().is_call()),
            second.filter(|it| it.kind().is_call()),
        ) else {
            return;
        };
        let method = first.method_name().unwrap_or_default();
        let is_checked = match method {
            "start_with?" | "end_with?" => true,
            "starts_with?" | "ends_with?" => self.has_active_support,
            _ => false,
        };
        let (Some(string), Some(other)) = (first.receiver(), second.receiver()) else {
            return;
        };
        if !is_checked
            || !second.is_method(method)
            || !string.same_code(other)
            || !second.arguments().all(is_pure)
        {
            return;
        }
        let arguments = first.arguments().chain(second.arguments());
        let arguments: Vec<&str> = arguments.map(Node::source).collect();
        let arguments = arguments.join(", ");
        let bang = first.parent().is_some_and(Node::is_prefix_bang);
        let message = format!(
            "Use `{}{}{}{method}({arguments})` instead of `{}`.",
            if bang { "!" } else { "" },
            string.source(),
            if first.kind() == Kind::Send {
                "."
            } else {
                "&."
            },
            node.source()
        );
        cx.offense_with_fix(node, message, |fixer, cx| {
            match (first.first_argument(), second.last_argument()) {
                (Some(start), Some(end)) => {
                    fixer.replace(Span::new(start.span().start, end.span().end), arguments);
                }
                _ => cx.hand_over("RuboCop fails where a call has no arguments to combine"),
            }
        });
    }
}

/// `a` of `!a`
fn negated(node: Node<'_>) -> Option<Node<'_>> {
    let is_negation = node.kind() == Kind::Send && node.is_method("!") && !node.has_arguments();
    node.receiver().filter(|_| is_negation)
}
