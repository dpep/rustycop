//! Letting the parser say whether some syntax is redundant: make the correction,
//! parse, and compare. RuboCop's `ReparsedEquivalence`.

use crate::plugin::{Cx, Fixer, Kind, Node, Part};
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

    /// The corrected node, if the correction leaves its first and last tokens as they
    /// are, so that what is around it can't tell. Parsing just that is often enough.
    fn alone(&self, _node: Node<'_>) -> Option<String> {
        None
    }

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
            let parses = scope.is_none_or(parses_alone);
            let is_same = |node: &Node<'a>| parses && is_same_alone(cx, *node, reparsed);
            let (same, unsure): (Vec<_>, Vec<_>) = group.into_iter().partition(is_same);
            verified.extend(same);
            if !unsure.is_empty() {
                verify(cx, scope, &unsure, reparsed, &mut verified);
            }
        }
    }
    verified
}

/// Whether a scope taken out of its file means the same as in it. In `def a.b`, `a` may
/// be a variable from outside, and a heredoc may end after the code it is in.
fn parses_alone(scope: Node<'_>) -> bool {
    let body = scope.body().map(Node::id);
    let around_body = scope.children().filter(|child| Some(child.id()) != body);
    let is_from_outside = |node: Node<'_>| match node.kind() {
        Kind::Lvar => true,
        // Those are its own.
        Kind::Args => false,
        _ => node.descendants().any(|inside| inside.kind() == Kind::Lvar),
    };
    let ends_inside = |heredoc: Node<'_>| {
        let end = heredoc.loc(Part::HeredocEnd);
        end.is_some_and(|end| end.end <= scope.span().end)
    };
    !around_body.clone().any(is_from_outside) && scope.heredocs().all(ends_inside)
}

/// Whether the corrected node parses to the same without what is around it, but for the
/// local variables it uses. Then it does so in its place as well.
fn is_same_alone(cx: &Cx<'_>, node: Node<'_>, reparsed: &impl Reparsed) -> bool {
    let corrected = reparsed.alone(node);
    let Some(corrected) = corrected.filter(|_| !node.source().contains("__LINE__")) else {
        return false;
    };
    let mut variables: Vec<&str> = Vec::new();
    for variable in node.each_node().filter(|n| n.kind() == Kind::Lvar) {
        variables.extend(variable.name().filter(|name| !variables.contains(name)));
    }
    let mut code = String::with_capacity(corrected.len() + 16 * variables.len());
    for name in &variables {
        code.extend([name, "="]);
    }
    if !variables.is_empty() {
        code.push_str("nil;");
    }
    code.push_str(&corrected);
    let Some(alone) = cx.parse(code) else {
        return false;
    };
    let same = match variables.is_empty() {
        true => alone.root(),
        false => alone.root().and_then(|all| all.children().last()),
    };
    reparsed.is_same(Some(node), same)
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
