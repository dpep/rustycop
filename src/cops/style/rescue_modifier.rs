//! Adapted from RuboCop's `style/rescue_modifier.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::alignment::Alignment;
use crate::cops::support::ignored_node::{ignore_node, is_ignored_node};
use crate::cops::support::parentheses::{has_parentheses, remove_parentheses};
use crate::cops::support::rescue_node::is_rescue_modifier;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/RescueModifier", |config| {
        Ok(RescueModifier {
            is_old: config.target_ruby() < (2, 7),
            width: Alignment::new(config).width.max(0) as usize,
        })
    })
}

struct RescueModifier {
    /// In `a, b = c rescue d`, the `rescue` is around the assignment.
    is_old: bool,
    width: usize,
}

impl Cop for RescueModifier {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Resbody])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(rescue) = node.parent().filter(|_| is_rescue_modifier(cx, node)) else {
            return;
        };
        let assignment = rescue.parent().filter(|p| p.kind() == Kind::Masgn);
        if self.is_old && assignment.is_some() {
            return cx.hand_over("`a, b = c rescue d` before Ruby 2.7");
        }
        let message = "Avoid using `rescue` in its modifier form.";
        cx.offense_with_fix(rescue, message, |fixer, cx| {
            let (Some(operation), Some(result)) = (rescue.body(), node.body()) else {
                return;
            };
            let clauses = rescue.ancestors().filter(|n| n.kind() == Kind::Resbody);
            let mut around = clauses.filter_map(Node::parent);
            if last_heredoc_end(node).is_some() || around.any(|rescue| is_ignored_node(cx, rescue))
            {
                return;
            }
            let parentheses = rescue.parent().filter(|parent| has_parentheses(*parent));
            let gone = usize::from(parentheses.is_some());
            let column = cx.column(rescue.span().start) as usize;
            let offset = " ".repeat(column.saturating_sub(gone));
            let inside = " ".repeat((column + self.width).saturating_sub(gone));

            if operation.kind() == Kind::Array && !operation.is_bracketed() {
                fixer.wrap(operation, "[", "]");
            }
            fixer.remove(Span::new(operation.span().end, rescue.span().end));
            fixer.insert_before(operation, format!("begin\n{inside}"));
            fixer.insert_after(
                last_heredoc_end(operation).unwrap_or(operation.span()),
                format!("\n{offset}rescue\n{inside}{}\n{offset}end", result.source()),
            );
            if let Some(parentheses) = parentheses {
                remove_parentheses(fixer, parentheses, cx);
            }
            ignore_node(cx, rescue);
        });
    }
}

fn last_heredoc_end(node: Node<'_>) -> Option<Span> {
    let heredocs = node.each_node().filter(|node| node.is_heredoc());
    let ends = heredocs.filter_map(|heredoc| heredoc.loc(Part::HeredocEnd));
    ends.max_by_key(|end| end.end)
}
