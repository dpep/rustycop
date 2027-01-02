//! Adapted from RuboCop's `lint/useless_default_value_argument.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::allowed_receivers::AllowedReceivers;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/UselessDefaultValueArgument", |config| {
        Ok(UselessDefaultValueArgument {
            allowed_receivers: AllowedReceivers::new(config),
        })
    })
}

struct UselessDefaultValueArgument {
    allowed_receivers: AllowedReceivers,
}

impl Cop for UselessDefaultValueArgument {
    fn interests(&self) -> Interests {
        Interests::new().calls(&["fetch", "new"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        // RuboCop doesn't ask whether the block is the call's, or has it as its body.
        let block = node.parent().filter(|it| it.kind().is_any_block());
        let Some((before, default)) = block.and_then(Node::send_node).and_then(default_value)
        else {
            return;
        };
        let is_allowed = |it| self.allowed_receivers.allow(it);
        if node.receiver().is_none_or(is_allowed)
            || default.kind() == Kind::Hash && !default.has_braces()
        {
            return;
        }
        let message = "Block supersedes default value argument.";
        cx.offense_with_fix(default, message, |fixer, _| {
            fixer.remove(Span::new(before.span().end, default.span().end));
        });
    }
}

/// `default_value_argument_and_block`: the argument before it, and it
fn default_value(call: Node<'_>) -> Option<(Node<'_>, Node<'_>)> {
    let receiver = call.receiver()?;
    let is_new =
        || call.kind() == Kind::Send && call.is_method("new") && receiver.is_global_const("Array");
    let mut arguments = call.arguments();
    let (first, second) = (arguments.next()?, arguments.next()?);
    let is_known = call.kind().is_call() && call.is_method("fetch") || is_new();
    (is_known && arguments.is_empty()).then_some((first, second))
}
