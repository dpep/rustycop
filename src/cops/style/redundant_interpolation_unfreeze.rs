//! Adapted from RuboCop's `style/redundant_interpolation_unfreeze.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::frozen_string_literal::is_uninterpolated;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/RedundantInterpolationUnfreeze", |_| {
        Ok(RedundantInterpolationUnfreeze)
    })
    .min_ruby(3, 0)
}

struct RedundantInterpolationUnfreeze;

impl Cop for RedundantInterpolationUnfreeze {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Dstr])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(call) = node.parent().filter(|it| it.kind() == Kind::Send) else {
            return;
        };
        let Some(at) = unfreezing(call, node).filter(|_| !is_uninterpolated(node)) else {
            return;
        };
        let mut comments = cx.comments_in(call).iter();
        if comments.any(|it| !node.span().contains(it.span)) {
            return;
        }
        let message = "Don't unfreeze interpolated strings as they are already unfrozen.";
        cx.offense_with_fix(at, message, |fixer, _| {
            fixer.remove(Span::new(call.span().start, node.span().start));
            fixer.remove(Span::new(node.span().end, call.span().end));
        });
    }
}

/// `redundant_unfreeze?`: where `+a`, `a.dup` or `String.new(a)` says so.
fn unfreezing(call: Node<'_>, string: Node<'_>) -> Option<Span> {
    let (receiver, selector) = (call.receiver()?, call.selector()?);
    if receiver.is(string) {
        let is_copy = call.is_method("+@") || call.is_method("dup");
        return (is_copy && !call.has_arguments()).then_some(selector);
    }
    let is_new = call.is_method("new") && receiver.is_global_const("String");
    (is_new && call.arguments().count() == 1).then(|| Span::new(call.span().start, selector.end))
}
