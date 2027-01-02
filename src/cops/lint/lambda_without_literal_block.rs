//! Adapted from RuboCop's `lint/lambda_without_literal_block.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::heredoc;
use crate::cops::support::util::only;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/LambdaWithoutLiteralBlock", |_| {
        Ok(LambdaWithoutLiteralBlock)
    })
}

struct LambdaWithoutLiteralBlock;

impl Cop for LambdaWithoutLiteralBlock {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["lambda"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(argument) = node.first_argument() else {
            return;
        };
        let is_in_block = node.parent().is_some_and(|it| it.kind() == Kind::Block);
        if is_in_block || is_given_symbol(node) {
            return;
        }
        let message =
            "lambda without a literal block is deprecated; use the proc without lambda instead.";
        cx.offense_with_fix(node, message, |fixer, cx| {
            if !heredoc::is_or_comment_lost(cx, node, argument.span()) {
                let source = argument.source();
                fixer.replace(node, source.strip_prefix('&').unwrap_or(source));
            }
        });
    }
}

/// `lambda(&:a)`
fn is_given_symbol(node: Node<'_>) -> bool {
    let block = only(node.arguments()).filter(|it| it.kind() == Kind::BlockPass);
    let value = block.and_then(Node::first_child);
    node.receiver().is_none() && value.is_some_and(|it| it.kind() == Kind::Sym)
}
