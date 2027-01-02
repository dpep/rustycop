//! Adapted from RuboCop's `style/redundant_double_splat_hash_braces.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Fixer, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/RedundantDoubleSplatHashBraces", |_| {
        Ok(RedundantDoubleSplatHashBraces)
    })
}

struct RedundantDoubleSplatHashBraces;

impl Cop for RedundantDoubleSplatHashBraces {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Hash])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(parent) = node.parent() else {
            return;
        };
        if !(parent.kind().is_call() || parent.kind() == Kind::Kwsplat)
            || !node.has_braces()
            || node.pairs().next().is_none()
            || node.pairs().any(Node::has_hash_rocket)
            || !is_merged(parent)
        {
            return;
        }
        let mut ancestors = node.ancestors();
        let Some(splat) = ancestors.find(|it| it.kind() == Kind::Kwsplat) else {
            return;
        };
        if is_allowed(splat) {
            return;
        }
        let merges: Vec<Node<'a>> = merges(splat).collect();
        if merges.last().is_some_and(|it| it.loc(Part::Dot).is_none()) {
            cx.hand_over("RuboCop fails on a `merge` without a receiver here");
            return;
        }
        let message =
            "Remove the redundant double splat and braces, use keyword arguments directly.";
        cx.offense_with_fix(splat, message, |fixer, _| {
            correct(fixer, node, splat, &merges);
        });
    }
}

/// `mergeable?`: the calls around it, up to something else, are all of `merge`.
fn is_merged(node: Node<'_>) -> bool {
    let mut around = std::iter::once(node).chain(node.ancestors());
    around
        .find(|it| !is_merge(*it))
        .is_none_or(|it| !it.kind().is_call())
}

fn is_merge(node: Node<'_>) -> bool {
    node.kind().is_call() && (node.is_method("merge") || node.is_method("merge!"))
}

/// `allowed_double_splat_receiver?`: what it splats doesn't start with a hash.
fn is_allowed(splat: Node<'_>) -> bool {
    let Some(value) = splat.first_child() else {
        return true;
    };
    if value.kind().is_any_block() {
        return true;
    }
    if !value.kind().is_call() {
        return false;
    }
    let receivers = std::iter::successors(value.receiver(), |it| it.receiver());
    receivers.last().is_none_or(|it| it.kind() != Kind::Hash)
}

fn merges(splat: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    let nodes = splat.descendants();
    nodes.filter(|it| is_merge(*it) && is_merged(*it))
}

fn correct(fixer: &mut Fixer, hash: Node<'_>, splat: Node<'_>, merges: &[Node<'_>]) {
    let (Some(begin), Some(end)) = (hash.loc(Part::Begin), hash.loc(Part::End)) else {
        return;
    };
    let (Some(first), Some(last)) = (hash.first_child(), hash.children().last()) else {
        return;
    };
    if let Some(operator) = splat.loc(Part::Operator) {
        fixer.remove(operator);
    }
    fixer.remove(Span::new(begin.start, first.span().start));
    fixer.remove(Span::new(last.span().end, end.end));
    let dot = merges.last().and_then(|it| it.loc(Part::Dot));
    if let (Some(outer), Some(dot)) = (merges.first(), dot) {
        let arguments = merges.iter().rev().map(|call| {
            let arguments: Vec<String> = call.arguments().map(as_keywords).collect();
            format!(", {}", arguments.join(", "))
        });
        let arguments: String = arguments.collect();
        // The last of them can be in an argument, after the outer one's end.
        let (from, to) = (dot.start, outer.span().end);
        fixer.replace(Span::new(from.min(to), from.max(to)), arguments);
    }
}

fn as_keywords(argument: Node<'_>) -> String {
    if argument.kind() != Kind::Hash {
        return format!("**{}", argument.source());
    }
    if !argument.has_braces() {
        return argument.source().to_owned();
    }
    let pairs: Vec<&str> = argument.pairs().map(Node::source).collect();
    pairs.join(", ")
}
