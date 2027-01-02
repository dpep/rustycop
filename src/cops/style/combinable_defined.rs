//! Adapted from RuboCop's `style/combinable_defined.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::range_help::{Side, Space, offset_by, with_surrounding_space};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/CombinableDefined", |_| Ok(CombinableDefined))
}

struct CombinableDefined;

impl Cop for CombinableDefined {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::And])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let is_and = |it: Node<'_>| it.kind() == Kind::And;
        let terms = || {
            let nodes = node.descendants().filter(move |it| !is_and(*it));
            nodes.filter(move |it| it.parent().is_some_and(is_and))
        };
        if !terms().all(|it| it.kind() == Kind::Defined) {
            return;
        }
        let subjects = terms().filter_map(Node::first_argument);
        let subjects = subjects.filter(|it| it.is_any(&[Kind::Const, Kind::Send, Kind::Csend]));
        let subjects: Vec<_> = subjects.collect();
        let scopes = subjects
            .iter()
            .filter_map(|it| it.namespace().or(it.receiver()));
        let scopes: Vec<_> = scopes.collect();
        let is_scope = |it: &Node<'_>| scopes.iter().any(|scope| scope.same_code(*it));
        if let Some(subject) = subjects.into_iter().find(is_scope) {
            cx.offense_with_fix(node, "Combine nested `defined?` calls.", |fixer, cx| {
                if let Some(term) = range_of_term(subject, cx) {
                    fixer.remove(term);
                }
            });
        }
    }
}

/// `remove_term`: the term and its operator, which RuboCop finds in the text.
fn range_of_term(subject: Node<'_>, cx: &Cx<'_>) -> Option<Span> {
    let term = subject.parent()?;
    let parent = term.parent()?;
    let (code, span) = (cx.source().text(), term.span());
    let range = if parent.rhs()?.same_code(term) {
        let before = &code[..span.start as usize];
        let operator = before.rfind("&&").max(before.rfind("and"))?;
        Span::new(offset_by(cx, operator as u32, -1), span.end)
    } else {
        let after = &code[span.end as usize..];
        let end = |word: &str| Some(after.find(word)? + word.len());
        let end = [end("&&"), end("and")].into_iter().flatten().min()?;
        Span::new(span.start, span.end + end as u32)
    };
    let space = Space {
        side: Side::Right,
        newlines: false,
        ..Space::default()
    };
    Some(with_surrounding_space(cx, range, space))
}
