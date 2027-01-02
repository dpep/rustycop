//! Adapted from RuboCop's `style/single_argument_dig.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::heredoc::is_or_comment_in;
use crate::cops::support::ignored_node::{ignore_node, is_part_of_ignored_node};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/SingleArgumentDig", |config| {
        let digs_in_chains = config.is_enabled("Style/DigChain");
        Ok(SingleArgumentDig { digs_in_chains })
    })
}

struct SingleArgumentDig {
    digs_in_chains: bool,
}

impl Cop for SingleArgumentDig {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["dig"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(receiver) = node.receiver() else {
            return;
        };
        let mut arguments = node.arguments();
        let (Some(key), None) = (arguments.next(), arguments.next()) else {
            return;
        };
        if key.is_any(&OTHERS)
            || self.digs_in_chains && (is_dig(receiver) || node.parent().is_some_and(is_dig))
        {
            return;
        }
        let access = format!("{}[{}]", receiver.source(), key.source());
        let message = format!("Use `{access}` instead of `{}`.", node.source());
        cx.offense_with_fix(node, message, |fixer, cx| {
            let start = node
                .loc(Part::Begin)
                .map_or(key.span().start, |begin| begin.end);
            let opening = Span::new(receiver.span().end, start);
            if is_part_of_ignored_node(cx, node) || is_or_comment_in(cx, opening) {
                return;
            }
            fixer.replace(opening, "[");
            match node.loc(Part::End).filter(|_| node.is_parenthesized()) {
                Some(end) => fixer.replace(end, "]"),
                None => fixer.insert_after(key, "]"),
            }
        });
        ignore_node(cx, node);
    }
}

const OTHERS: [Kind; 5] = [
    Kind::Splat,
    Kind::BlockPass,
    Kind::ForwardedRestarg,
    Kind::ForwardedArgs,
    Kind::Hash,
];

/// `dig?`
fn is_dig(call: Node<'_>) -> bool {
    call.kind().is_call()
        && call.is_method("dig")
        && call.has_arguments()
        && !call
            .arguments()
            .any(|it| it.is_any(&[Kind::Hash, Kind::BlockPass]))
}
