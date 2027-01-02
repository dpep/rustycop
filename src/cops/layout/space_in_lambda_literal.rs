//! Adapted from RuboCop's `layout/space_in_lambda_literal.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::plugin::{Cop, CopDef, Cx, Interests, Node, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/SpaceInLambdaLiteral", |config| {
        let styles = [("require_space", true), ("require_no_space", false)];
        let with_space = EnforcedStyle::new(config, &styles)?;
        Ok(SpaceInLambdaLiteral { with_space })
    })
}

struct SpaceInLambdaLiteral {
    with_space: EnforcedStyle<bool>,
}

impl Cop for SpaceInLambdaLiteral {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["lambda"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(block) = node.parent().filter(|_| node.is_lambda_literal()) else {
            return;
        };
        let args = block.args().filter(|args| args.first_child().is_some());
        let Some(args) = args.map(Node::span) else {
            return;
        };
        let space = Span::new(node.span().end, args.start);
        if space.is_empty() != self.with_space.chosen() {
            return;
        }
        if space.is_empty() {
            let message = "Use a space between `->` and `(` in lambda literals.";
            let at = Span::new(block.span().start, args.end);
            cx.offense_with_fix(at, message, |fixer, _| fixer.insert_before(args, " "));
        } else {
            let message = "Do not use spaces between `->` and `(` in lambda literals.";
            cx.offense_with_fix(space, message, |fixer, _| fixer.remove(space));
        }
    }
}
