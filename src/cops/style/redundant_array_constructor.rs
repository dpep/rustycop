//! Adapted from RuboCop's `style/redundant_array_constructor.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::heredoc;
use crate::cops::support::util::sent_to;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/RedundantArrayConstructor", |_| {
        Ok(RedundantArrayConstructor)
    })
}

struct RedundantArrayConstructor;

impl Cop for RedundantArrayConstructor {
    fn interests(&self) -> Interests {
        Interests::new().consts(&["Array"]).sends(&["Array"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let call = match node.kind() {
            Kind::Const => sent_to(node),
            _ => Some(node),
        };
        let Some(node) = call else {
            return;
        };
        let Some((constructor, literal)) = constructor_and_literal(node) else {
            return;
        };
        let message = "Remove the redundant `Array` constructor.";
        cx.offense_with_fix(constructor, message, |fixer, cx| {
            if !loses_comment_or_heredoc(node, literal, cx) {
                fixer.remove(Span::new(node.span().start, literal.start));
                fixer.remove(Span::new(literal.end, node.span().end));
            }
        });
    }
}

/// `redundant_array_constructor`
fn constructor_and_literal(node: Node<'_>) -> Option<(Span, Span)> {
    let selector = node.selector()?;
    let array = || {
        let mut arguments = node.arguments();
        let array = arguments.next().filter(|it| it.kind() == Kind::Array);
        array.filter(|_| arguments.next().is_none())
    };
    let Some(receiver) = node.receiver() else {
        let is_conversion = node.is_method("Array");
        return Some((selector, array().filter(|_| is_conversion)?.span()));
    };
    if !receiver.is_global_const("Array") {
        return None;
    }
    if node.is_method("new") {
        return Some((receiver.span().join(selector), array()?.span()));
    }
    let brackets = Span::new(selector.start, node.span().end);
    node.is_method("[]").then_some((receiver.span(), brackets))
}

/// `removes_comment_or_heredoc?`. Only a heredoc's end can be in the call and not in the array.
fn loses_comment_or_heredoc(node: Node<'_>, literal: Span, cx: &Cx<'_>) -> bool {
    if node.is_single_line() {
        return false;
    }
    let is_lost = |at: Span| node.span().contains(at) && !literal.contains(at);
    let mut comments = cx.comments_in(node).iter();
    comments.any(|comment| is_lost(comment.span))
        || heredoc::all(cx).any(|it| it.loc(Part::HeredocEnd).is_some_and(is_lost))
}
