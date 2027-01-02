//! Adapted from RuboCop's `style/keyword_arguments_merging.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/KeywordArgumentsMerging", |_| {
        Ok(KeywordArgumentsMerging)
    })
}

struct KeywordArgumentsMerging;

impl Cop for KeywordArgumentsMerging {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Kwsplat])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let call = node.parent().and_then(Node::parent);
        let Some(merge) = call.and_then(merged_keywords) else {
            return;
        };
        if merge.arguments().any(|it| it.kind() == Kind::BlockPass) {
            return;
        }
        let message = "Provide additional arguments directly rather than using `merge`.";
        cx.offense_with_fix(merge, message, |fixer, cx| {
            let Some(hash) = merge.receiver() else {
                return cx.hand_over("`merge` without a receiver");
            };
            let others: Vec<String> = merge.arguments().map(as_keywords).collect();
            let keywords = format!("**{}, {}", hash.source(), others.join(", "));
            fixer.replace(node, keywords);
        });
    }
}

/// `merge_kwargs?`: the `a.merge(b)` in `call(**a.merge(b))`
fn merged_keywords(call: Node<'_>) -> Option<Node<'_>> {
    let keywords = call.last_argument().filter(|_| call.kind() == Kind::Send)?;
    let first = keywords
        .first_child()
        .filter(|_| keywords.kind() == Kind::Hash)?;
    let merge = first
        .first_child()
        .filter(|_| first.kind() == Kind::Kwsplat)?;
    (merge.kind() == Kind::Send && merge.is_method("merge")).then_some(merge)
}

fn as_keywords(hash: Node<'_>) -> String {
    let source = hash.source();
    match hash.kind() {
        Kind::Hash if hash.has_braces() => source[1..source.len() - 1].to_owned(),
        Kind::Hash => source.to_owned(),
        _ => format!("**{source}"),
    }
}
