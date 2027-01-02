//! Adapted from RuboCop's `style/dig_chain.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::comments_help::comments_on_lines;
use crate::cops::support::dig_help::is_dig;
use crate::cops::support::heredoc;
use crate::cops::support::ignored_node::{ignore_node, is_ignored_node};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/DigChain", |_| Ok(DigChain))
}

struct DigChain;

impl Cop for DigChain {
    fn interests(&self) -> Interests {
        Interests::new().calls(&["dig"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if node.loc(Part::Dot).is_none() || !is_dig(node) || is_ignored_node(cx, node) {
            return;
        }
        let mut calls = vec![node];
        while let Some(before) = calls[calls.len() - 1].receiver().filter(|it| is_dig(*it)) {
            ignore_node(cx, before);
            calls.push(before);
        }
        let Some(name) = calls[calls.len() - 1]
            .selector()
            .filter(|_| calls.len() > 1)
        else {
            return;
        };
        let keys: Vec<_> = calls.iter().rev().flat_map(|it| it.arguments()).collect();
        let (_, before_last) = keys.split_last().expect("each call has arguments");
        if before_last
            .iter()
            .any(|it| it.kind() == Kind::ForwardedArgs)
        {
            return;
        }
        let sources: Vec<&str> = keys.iter().map(|it| it.source()).collect();
        let prefer = format!("dig({})", sources.join(", "));
        let at = name.to(node.span());
        let message = format!("Use `{prefer}` instead of chaining.");
        cx.offense_with_fix(at, message, |fixer, cx| {
            if loses_heredoc(at, &keys, cx) {
                return;
            }
            fixer.replace(at, prefer);
            let comments: Vec<Span> = comments_on_lines(node, cx).collect();
            for comment in comments.into_iter().rev().filter(|it| it.start < at.end) {
                fixer.insert_before(node, format!("{}\n", cx.text(comment)));
            }
        });
    }
}

/// The body of a heredoc is among the calls, and its opening in an argument that is kept.
fn loses_heredoc(at: Span, keys: &[Node<'_>], cx: &Cx<'_>) -> bool {
    let mut ends = heredoc::all(cx).filter_map(|it| it.loc(Part::HeredocEnd));
    cx.text(at).contains('\n')
        && ends.any(|end| at.contains(end) && !keys.iter().any(|it| it.span().contains(end)))
}
