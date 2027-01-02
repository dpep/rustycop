//! Adapted from rubocop-performance's `performance/case_when_splat.rb` (MIT, Copyright (c) 2012-26 Bozhidar Batsov).

use crate::cops::support::comments_help::comments_on_lines;
use crate::cops::support::duplication::ByCode;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Span};

const MESSAGE: &str = "Reordering `when` conditions with a splat to the end of the `when` branches can improve performance.";

pub(crate) fn def() -> CopDef {
    CopDef::new("Performance/CaseWhenSplat", |_| Ok(CaseWhenSplat))
}

struct CaseWhenSplat;

impl Cop for CaseWhenSplat {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Case])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let has = |node: Node<'_>, kind| node.children().any(|it| it.kind() == kind);
        if !node.when_branches().any(|when| has(when, Kind::Splat)) {
            return;
        }
        let branches: Vec<Node<'_>> = node.when_branches().collect();
        let is_plain = |it: Node<'_>| it.kind() != Kind::Splat || has(it, Kind::Array);
        let has_plain = |when: &Node<'a>| when.conditions().any(is_plain);
        let Some(last_plain) = branches.iter().rposition(has_plain) else {
            return;
        };
        let indices = branches.iter().copied().enumerate().rev();
        let mut first_indices = None;
        for (index, &when) in branches[..=last_plain].iter().enumerate() {
            let conditions: Vec<Node<'_>> = when.conditions().collect();
            // Of the last one, only what has something after it.
            let end = match index == last_plain {
                true => conditions.iter().rposition(|&it| is_plain(it)).unwrap_or(0),
                false => conditions.len(),
            };
            let Some(splat) = conditions[..end].iter().find(|&&it| !is_plain(it)) else {
                continue;
            };
            let at = Span::new(when.span().start, splat.span().end);
            // `branch_index` is that of the first branch with the same code.
            let first_indices: &ByCode<'_, usize> = first_indices
                .get_or_insert_with(|| indices.clone().map(|(index, it)| (it, index)).collect());
            let first = first_indices.get(when).copied().unwrap_or(index);
            cx.offense_with_fix(at, MESSAGE, |fixer, cx| {
                let sources = |is_splat: bool| {
                    let those = conditions.iter().copied();
                    let those = those.filter(move |it| (it.kind() == Kind::Splat) == is_splat);
                    those.map(Node::source)
                };
                let sorted: Vec<&str> = sources(false).chain(sources(true)).collect();
                let sorted = sorted.join(", ");
                if first == last_plain {
                    let (first, last) = (conditions[0], conditions[conditions.len() - 1]);
                    fixer.replace(Span::new(first.span().start, last.span().end), sorted);
                } else if first + 1 < index {
                    cx.hand_over("RuboCop fails for the third `when` with the same code");
                } else {
                    let next = branches[first + 1].span().start;
                    fixer.remove(Span::new(when.span().start, next));
                    fixer.insert_after(branches[branches.len() - 1], moved(when, &sorted, cx));
                }
            });
        }
    }
}

/// `reordering_correction`: the branch, to go after the last one
fn moved(when: Node<'_>, conditions: &str, cx: &Cx<'_>) -> String {
    let indent = |at: Span| " ".repeat(cx.column(at.start) as usize);
    let mut code = format!("\n{}when {conditions}", indent(when.span()));
    match when.body() {
        Some(body) if body.first_line() == when.first_line() => {
            code.extend([" then ", body.source()]);
        }
        Some(body) => code.extend(["\n", &indent(body.span()), body.source()]),
        None => code.push('\n'),
    }
    let comments = comments_on_lines(when, cx);
    let comments: Vec<String> = comments.map(|it| indent(it) + cx.text(it)).collect();
    code + &comments.join("\n")
}
