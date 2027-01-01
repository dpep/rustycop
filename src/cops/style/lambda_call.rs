//! Adapted from RuboCop's `style/lambda_call.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::ignored_node::{ignore_node, is_part_of_ignored_node};
use crate::plugin::{Cop, CopDef, Cx, Interests, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/LambdaCall", |config| {
        let styles = [("call", true), ("braces", false)];
        let wants_name = EnforcedStyle::new(config, &styles)?;
        Ok(LambdaCall { wants_name })
    })
}

struct LambdaCall {
    /// `a.call(b)`, and not `a.(b)`.
    wants_name: EnforcedStyle<bool>,
}

impl Cop for LambdaCall {
    fn interests(&self) -> Interests {
        Interests::new().calls(&["call"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let (Some(receiver), Some(dot)) = (node.receiver(), node.loc(Part::Dot)) else {
            return;
        };
        let span = node.span();
        let has_heredoc = |it: Node<'_>| it.is_heredoc() || it.heredocs().next().is_some();
        if cx.comments_in(node).iter().any(|it| span.contains(it.span))
            || node.arguments().any(has_heredoc)
        {
            return;
        }
        let wants_name = self.wants_name.chosen();
        if wants_name != node.is_implicit_call() {
            self.wants_name.correct_style_detected(cx);
            return;
        }
        let arguments: Vec<&str> = node.arguments().map(Node::source).collect();
        let call = match arguments.join(", ") {
            _ if wants_name && arguments.is_empty() => "call".to_owned(),
            arguments if wants_name => format!("call({arguments})"),
            arguments => format!("({arguments})"),
        };
        let prefer = format!("{}{}{call}", receiver.source(), cx.text(dot));
        let current = node.source();
        let message = format!("Prefer the use of `{prefer}` over `{current}`.");
        cx.offense_with_fix(node, message, |fixer, cx| {
            if is_part_of_ignored_node(cx, node) {
                return;
            }
            self.wants_name.opposite_style_detected(cx);
            fixer.replace(node, prefer);
            ignore_node(cx, node);
        });
    }
}
