//! Letting the parser say whether some syntax is redundant: make the correction,
//! parse, and compare. RuboCop's `ReparsedEquivalence`.

use crate::plugin::{Cx, Fixer, Kind, Node};
use std::borrow::Cow;

/// Files with more code in one scope than this come from generators.
const MAX_SIZE: u32 = 64 * 1024;

/// What to do about code in a scope too large to parse again and again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Oversized {
    /// Believe the cop.
    Report,
    Verify,
}

/// The corrections to verify, and how to compare.
pub trait Reparsed {
    fn correct<'a>(&self, fixer: &mut Fixer, node: Node<'a>, cx: &Cx<'a>);

    /// Changes both sides before they are parsed: `preprocess_reparsed_source`.
    fn preprocess<'t>(&self, code: &'t str) -> Cow<'t, str> {
        code.into()
    }

    /// Whether the trees mean the same. `None` for no code.
    fn is_same(&self, before: Option<Node<'_>>, after: Option<Node<'_>>) -> bool {
        match (before, after) {
            (Some(before), Some(after)) => before.same_code(after),
            (None, None) => true,
            _ => false,
        }
    }
}

/// `verified_by_reparse`: the nodes whose correction parses to the same.
///
/// Those in one method or class are corrected together, and apart only if that
/// fails.
pub fn verified_by_reparse<'a>(
    cx: &Cx<'a>,
    nodes: &[Node<'a>],
    oversized: Oversized,
    reparsed: &impl Reparsed,
) -> Vec<Node<'a>> {
    let mut groups: Vec<(Option<Node<'a>>, Vec<Node<'a>>)> = Vec::new();
    for &node in nodes {
        let scope = scope(node);
        let id = |scope: Option<Node<'_>>| scope.map(Node::id);
        match groups
            .iter_mut()
            .rev()
            .find(|(other, _)| id(*other) == id(scope))
        {
            Some((_, group)) => group.push(node),
            None => groups.push((scope, vec![node])),
        }
    }
    let mut verified = Vec::new();
    for (scope, group) in groups {
        let size = scope.map_or(cx.source().text().len() as u32, |scope| scope.span().len());
        if oversized == Oversized::Report && size > MAX_SIZE {
            verified.extend(group);
        } else {
            verify(cx, scope, &group, reparsed, &mut verified);
        }
    }
    verified
}

/// `correction_parses?`: whether the code is valid after a correction inside the node,
/// whatever it means.
pub fn correction_parses<'a>(
    cx: &Cx<'a>,
    node: Node<'a>,
    correct: impl FnOnce(&mut Fixer),
) -> bool {
    let Some(edited) = cx.edited(correct) else {
        return false;
    };
    // Much faster than the whole file, which is only needed to be sure of a no.
    let parses_alone = scope(node).is_some_and(|scope| {
        let (before, rest) = cx.source().text().split_at(scope.span().start as usize);
        let after = &rest[scope.span().len() as usize..];
        let inside = edited.strip_prefix(before);
        let inside = inside.and_then(|inside| inside.strip_suffix(after));
        let parsed = inside.and_then(|inside| cx.parse(inside));
        let root = parsed.as_ref().and_then(|parsed| parsed.root());
        root.is_some_and(|root| root.kind() == scope.kind())
    });
    parses_alone || cx.parse(edited).is_some()
}

fn verify<'a>(
    cx: &Cx<'a>,
    scope: Option<Node<'a>>,
    nodes: &[Node<'a>],
    reparsed: &impl Reparsed,
    verified: &mut Vec<Node<'a>>,
) {
    if is_equivalent(cx, scope, nodes, reparsed) {
        verified.extend(nodes);
    } else if nodes.len() > 1 {
        let (first, second) = nodes.split_at(nodes.len() / 2);
        verify(cx, scope, first, reparsed, verified);
        verify(cx, scope, second, reparsed, verified);
    }
}

/// The innermost code around a node that parses on its own: no local variable
/// from outside is visible in it.
fn scope(node: Node<'_>) -> Option<Node<'_>> {
    use Kind::{Class, Def, Defs, Module, Sclass};
    node.ancestors()
        .find(|a| a.is_any(&[Def, Defs, Class, Module, Sclass]))
}

fn is_equivalent<'a>(
    cx: &Cx<'a>,
    scope: Option<Node<'a>>,
    nodes: &[Node<'a>],
    reparsed: &impl Reparsed,
) -> bool {
    let edited = cx.edited(|fixer| {
        for &node in nodes {
            reparsed.correct(fixer, node, cx);
        }
    });
    let Some(mut edited) = edited else {
        return false;
    };
    let text = cx.source().text();
    let mut original = text;
    if let Some(scope) = scope {
        let span = scope.span();
        let after = text.len() - span.end as usize;
        edited.truncate(edited.len() - after);
        edited.drain(..span.start as usize);
        original = scope.source();
    }
    let Some(edited) = cx.parse(reparsed.preprocess(&edited)) else {
        return false;
    };
    // Line numbers count from the start of what was parsed.
    let preprocessed = reparsed.preprocess(original);
    if matches!(preprocessed, Cow::Owned(_)) || original.contains("__LINE__") {
        let original = cx.parse(preprocessed);
        return original.is_some_and(|original| reparsed.is_same(original.root(), edited.root()));
    }
    reparsed.is_same(scope.or(cx.root()), edited.root())
}
