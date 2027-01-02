//! Letting the parser say whether some syntax is redundant: make the correction,
//! parse, and compare. RuboCop's `ReparsedEquivalence`.

use crate::plugin::{Cx, Fixer, Kind, Node, Part, Span};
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

    /// Whether the corrected node means the same, known without a parse.
    fn is_surely_same(&self, _node: Node<'_>, _cx: &Cx<'_>) -> bool {
        false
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
    let mut verified = Vec::new();
    for (scope, group) in grouped(nodes, scope) {
        let size = scope.map_or(cx.source().text().len() as u32, |scope| scope.span().len());
        if oversized == Oversized::Report && size > MAX_SIZE {
            verified.extend(group);
        } else {
            let is_cut = || carriage_returns(cx) > 0;
            let parses = scope.is_none_or(|scope| parses_alone(scope) && !is_cut());
            let is_same = |node: &Node<'a>| {
                let has_line_number = || node.source().contains("__LINE__");
                if !parses || has_line_number() {
                    return false;
                }
                reparsed.is_surely_same(*node, cx) || is_same_alone(cx, *node, reparsed)
            };
            let (same, unsure): (Vec<_>, Vec<_>) = group.into_iter().partition(is_same);
            verified.extend(same);
            if !unsure.is_empty() {
                let correct = |fixer: &mut Fixer, node| reparsed.correct(fixer, node, cx);
                verify(cx, scope, &unsure, &correct, reparsed, &mut verified);
            }
        }
    }
    verified
}

/// The same for places in the code rather than nodes, however large the file is.
pub fn verified_places(
    cx: &Cx<'_>,
    places: &[Span],
    correct: impl Fn(&mut Fixer, Span),
) -> Vec<Span> {
    let scope = |place: Span| {
        let holds = |node: &Node<'_>| node.has_span() && node.span().contains(place);
        let down = std::iter::successors(cx.root(), |node| node.children().find(holds));
        down.filter(|node| node.is_any(&SCOPES)).last()
    };
    let mut verified = Vec::new();
    for (scope, group) in grouped(places, scope) {
        verify(cx, scope, &group, &correct, &AsItIs, &mut verified);
    }
    verified
}

struct AsItIs;

impl Reparsed for AsItIs {
    fn correct<'a>(&self, _: &mut Fixer, _: Node<'a>, _: &Cx<'a>) {}
}

/// By scope, in the order they come.
fn grouped<'a, T: Copy>(
    items: &[T],
    scope: impl Fn(T) -> Option<Node<'a>>,
) -> Vec<(Option<Node<'a>>, Vec<T>)> {
    let mut groups: Vec<(Option<Node<'a>>, Vec<T>)> = Vec::new();
    for &item in items {
        let scope = scope(item);
        let id = |scope: Option<Node<'_>>| scope.map(Node::id);
        match groups
            .iter_mut()
            .rev()
            .find(|(other, _)| id(*other) == id(scope))
        {
            Some((_, group)) => group.push(item),
            None => groups.push((scope, vec![item])),
        }
    }
    groups
}

/// How many the file on disk has more than `cx.source().text()`.
fn carriage_returns(cx: &Cx<'_>) -> usize {
    cx.source().raw().len() - cx.source().text().len()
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
    let Some(corrected) = corrected else {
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

fn verify<'a, T: Copy>(
    cx: &Cx<'a>,
    scope: Option<Node<'a>>,
    items: &[T],
    correct: &impl Fn(&mut Fixer, T),
    reparsed: &impl Reparsed,
    verified: &mut Vec<T>,
) {
    if is_equivalent(cx, scope, items, correct, reparsed) {
        verified.extend(items);
    } else if items.len() > 1 {
        let (first, second) = items.split_at(items.len() / 2);
        verify(cx, scope, first, correct, reparsed, verified);
        verify(cx, scope, second, correct, reparsed, verified);
    }
}

/// The innermost code around a node that parses on its own: no local variable
/// from outside is visible in it.
fn scope(node: Node<'_>) -> Option<Node<'_>> {
    node.ancestors().find(|a| a.is_any(&SCOPES))
}

const SCOPES: [Kind; 5] = [
    Kind::Def,
    Kind::Defs,
    Kind::Class,
    Kind::Module,
    Kind::Sclass,
];

fn is_equivalent<'a, T: Copy>(
    cx: &Cx<'a>,
    scope: Option<Node<'a>>,
    items: &[T],
    correct: &impl Fn(&mut Fixer, T),
    reparsed: &impl Reparsed,
) -> bool {
    let edited = cx.edited(|fixer| {
        for &item in items {
            correct(fixer, item);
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
        // RuboCop takes the length of the file on disk off that of its own text, and so
        // cuts off a character for each carriage return that it doesn't have there.
        for _ in 0..carriage_returns(cx) {
            edited.pop();
        }
        if edited.len() < span.start as usize {
            return false;
        }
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
