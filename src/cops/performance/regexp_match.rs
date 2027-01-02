//! Adapted from rubocop-performance's `performance/regexp_match.rb` (MIT, Copyright (c) 2012-26 Bozhidar Batsov).

use crate::cops::support::regexp_tree::{self, Regexp};
use crate::cops::support::util::only;
use crate::plugin::{Cop, CopDef, Cx, Fixer, Interests, Kind, Node, NodeId, Part, Span};
use std::collections::HashMap;

pub(crate) fn def() -> CopDef {
    CopDef::new("Performance/RegexpMatch", |_| Ok(RegexpMatch)).min_ruby(2, 4)
}

struct RegexpMatch;

impl Cop for RegexpMatch {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::If, Kind::Case])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if node.kind() == Kind::If {
            if let Some(condition) = node.condition() {
                check(condition, cx);
            }
        } else if node.condition().is_none() {
            for condition in node.when_branches().flat_map(Node::conditions) {
                check(condition, cx);
            }
        }
    }
}

fn check<'a>(condition: Node<'a>, cx: &mut Cx<'a>) {
    if !is_match(condition, cx) || uses_last_match(condition, cx) {
        return;
    }
    let Some(selector) = condition.loc(Part::Selector) else {
        return;
    };
    let is_negated = condition.kind() == Kind::Send && condition.is_method("!~");
    let message = format!(
        "Use `{}match?` instead of `{}` when `MatchData` is not used.",
        if is_negated { "!" } else { "" },
        cx.text(selector)
    );
    cx.offense_with_fix(condition, message, |fixer, cx| {
        if condition.kind() == Kind::Send && condition.is_method("match") {
            return fixer.replace(selector, "match?");
        }
        let (left, right) = match condition.kind() {
            Kind::Send => (condition.receiver(), condition.first_argument()),
            _ => (condition.place(0), condition.place(1)),
        };
        if let (Some(left), Some(right)) = (left, right) {
            correct_operator(left, right, fixer, cx);
            if is_negated {
                fixer.insert_before(left, "!");
            }
        }
    });
}

fn correct_operator<'a>(left: Node<'a>, right: Node<'a>, fixer: &mut Fixer, cx: &Cx<'a>) {
    let has_match = |it: Node<'_>| it.is_any(&[Kind::Const, Kind::Regexp, Kind::Str, Kind::Sym]);
    let between = Span::new(left.span().end, right.span().start);
    if has_match(left) {
        fixer.replace(between, ".match?(");
    } else if has_match(right) {
        fixer.replace(between, ".match?(");
        fixer.replace(left, right.source());
        fixer.replace(right, left.source());
    } else {
        fixer.replace(between, "&.match?(");
    }
    if !cx.text(between).ends_with('(') {
        fixer.insert_after(right, ")");
    }
}

/// `match_node?`
fn is_match<'a>(node: Node<'a>, cx: &mut Cx<'a>) -> bool {
    if node.kind() == Kind::MatchWithLvasgn {
        let regexp = node.place(0).and_then(|it| Regexp::of(it, cx));
        return regexp.is_some_and(|it| {
            let mut exprs = it.exprs();
            !exprs.any(|expr| expr.part == regexp_tree::Part::Named)
        });
    }
    if node.kind() != Kind::Send {
        return false;
    }
    let is_literal = |it: Node<'_>| it.is_any(&[Kind::Regexp, Kind::Str, Kind::Sym]);
    let receiver = node.receiver();
    match node.method_name() {
        Some("match") => {
            let mut arguments = node.arguments();
            match (arguments.next(), arguments.next()) {
                (Some(argument), None) => is_literal(argument) || receiver.is_some_and(is_literal),
                (Some(_), Some(from)) => from.kind() == Kind::Int && arguments.next().is_none(),
                _ => false,
            }
        }
        Some("=~" | "!~") => receiver.is_some() && only(node.arguments()).is_some(),
        Some("===") => only(node.arguments()).is_some() && receiver.is_some_and(is_simple_regexp),
        _ => false,
    }
}

/// One line without interpolation, and with no more than one option.
fn is_simple_regexp(node: Node<'_>) -> bool {
    let mut parts = node.children();
    node.kind() == Kind::Regexp
        && parts.next().is_some_and(|it| it.kind() == Kind::Str)
        && only(parts).is_some_and(|it| it.kind() == Kind::Regopt && it.slots().count() < 2)
}

/// The matches in the code of one method, class or module, and what reads the last match.
#[derive(Default)]
struct Scope {
    /// In the order of the tree: the furthest that one until here counts from, and where
    /// this one starts.
    matches: Vec<(u32, u32)>,
    readers: Vec<u32>,
}

#[derive(Default)]
struct Scopes(Option<HashMap<Option<NodeId>, Scope>>);

/// `last_match_used?`: until the next match in the scope
fn uses_last_match<'a>(node: Node<'a>, cx: &mut Cx<'a>) -> bool {
    if cx.state::<Scopes>().0.is_none() {
        let scopes = scopes(cx);
        cx.state::<Scopes>().0 = Some(scopes);
    }
    let start = counts_from(node);
    let scope = scope_of(node).map(Node::id);
    let scopes = cx.state::<Scopes>().0.as_ref();
    let Some(scope) = scopes.and_then(|scopes| scopes.get(&scope)) else {
        return false;
    };
    let first = scope.readers.partition_point(|&reader| reader < start);
    let Some(&reader) = scope.readers.get(first) else {
        return false;
    };
    let next = scope.matches.partition_point(|&(from, _)| from <= start);
    scope
        .matches
        .get(next)
        .is_none_or(|&(_, next)| reader <= next)
}

fn scopes<'a>(cx: &mut Cx<'a>) -> HashMap<Option<NodeId>, Scope> {
    let mut scopes: HashMap<Option<NodeId>, Scope> = HashMap::new();
    for node in cx.root().into_iter().flat_map(Node::each_node) {
        let is_reader = reads_last_match(node);
        if !is_reader && !is_match(node, cx) {
            continue;
        }
        let root = scope_of(node);
        // `scope_body`: what is in a parameter or the superclass isn't looked at.
        let is_inside = |body: Node<'_>| body.is(node) || body.contains(node);
        if root.is_some_and(|root| !root.body().is_some_and(is_inside)) {
            continue;
        }
        let scope = scopes.entry(root.map(Node::id)).or_default();
        let start = node.span().start;
        if is_reader {
            scope.readers.push(start);
        } else {
            let before = scope.matches.last().map_or(0, |&(from, _)| from);
            scope.matches.push((before.max(counts_from(node)), start));
        }
    }
    for scope in scopes.values_mut() {
        scope.readers.sort_unstable();
    }
    scopes
}

/// `a =~ b` of `c if a =~ b` counts from `c`, which is where its match is read.
fn counts_from(node: Node<'_>) -> u32 {
    let around = node
        .parent()
        .filter(|it| it.kind() == Kind::If && it.is_modifier_form());
    around
        .and_then(Node::if_branch)
        .unwrap_or(node)
        .span()
        .start
}

/// `scope_root`
fn scope_of(node: Node<'_>) -> Option<Node<'_>> {
    let mut around = node.ancestors();
    around.find(|it| it.kind().is_any_def() || it.is_any(&[Kind::Class, Kind::Module]))
}

/// `last_matches`
fn reads_last_match(node: Node<'_>) -> bool {
    match node.kind() {
        Kind::BackRef | Kind::NthRef => true,
        Kind::Gvar => matches!(
            node.name(),
            Some(
                "$~" | "$MATCH"
                    | "$PREMATCH"
                    | "$POSTMATCH"
                    | "$LAST_PAREN_MATCH"
                    | "$LAST_MATCH_INFO"
            )
        ),
        Kind::Send => {
            node.is_method("last_match")
                && node
                    .receiver()
                    .is_some_and(|it| it.is_global_const("Regexp"))
                && node.arguments().count() < 2
        }
        _ => false,
    }
}
