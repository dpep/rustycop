//! Adapted from RuboCop's `style/parallel_assignment.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::alignment::Alignment;
use crate::cops::support::duplication::repeated;
use crate::cops::support::ignored_node::{ignore_node, is_part_of_ignored_node};
use crate::cops::support::rescue_node::is_rescue_modifier;
use crate::cops::support::util::inspect;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span};
use std::collections::HashSet;

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/ParallelAssignment", |config| {
        Ok(ParallelAssignment {
            is_old: config.target_ruby() < (2, 7),
            width: Alignment::new(config).width.max(0) as usize,
        })
    })
}

struct ParallelAssignment {
    /// In `a, b = c rescue d`, the `rescue` is around the assignment.
    is_old: bool,
    width: usize,
}

/// A target and its value.
type Pair<'a> = (Node<'a>, Node<'a>);

impl Cop for ParallelAssignment {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Masgn])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(mut values) = node.rhs() else { return };
        if values.kind() == Kind::Rescue {
            if self.is_old {
                return cx.hand_over("`a, b = c rescue d` before Ruby 2.7");
            }
            let Some(body) = values.body() else { return };
            values = body;
        }
        if values.kind() != Kind::Array || is_part_of_ignored_node(cx, node) {
            return;
        }
        let targets = node.assignments();
        let is_splat = |node: &Node<'_>| node.kind() == Kind::Splat;
        if targets.len() < 2
            || targets.len() != values.children().count()
            || targets.iter().any(is_splat)
            || values.children().any(|value| is_splat(&value))
        {
            return;
        }
        let pairs: Vec<Pair<'a>> = targets.into_iter().zip(values.children()).collect();
        if sorted(&pairs, true).is_none() || values.heredocs().next().is_some() {
            return;
        }
        let Some(order) = sorted(&pairs, false) else {
            return;
        };
        let place = Span::new(node.span().start, values.span().end);
        cx.offense_with_fix(
            place,
            "Do not use parallel assignment.",
            |fixer, cx| match self.correction(node, values, &order, cx) {
                Some((place, code)) => fixer.replace(place, code),
                None => cx.hand_over("the name of a symbol"),
            },
        );
        ignore_node(cx, node);
    }
}

impl ParallelAssignment {
    fn correction<'a>(
        &self,
        node: Node<'a>,
        values: Node<'a>,
        order: &[Pair<'a>],
        cx: &Cx<'a>,
    ) -> Option<(Span, String)> {
        let column = cx.column(node.span().start) as usize;
        let offset = " ".repeat(column);
        let inside = " ".repeat(column + self.width);
        let lines: Option<Vec<String>> = order
            .iter()
            .map(|(target, value)| Some(format!("{} = {}", target.source(), code_of(*value)?)))
            .collect();
        let lines = lines?;

        let parent = node.parent();
        if let Some(parent) = parent.filter(|parent| {
            parent.is_any(&[Kind::If, Kind::While, Kind::Until]) && parent.is_modifier_form()
        }) {
            let keyword = parent.loc(Part::Keyword)?;
            let condition = cx.text(Span::new(keyword.start, parent.span().end));
            let lines = lines.join(&format!("\n{inside}"));
            return Some((
                parent.span(),
                format!("{condition}\n{inside}{lines}\n{offset}end"),
            ));
        }
        let rescue = parent.filter(|parent| parent.kind() == Kind::Rescue);
        let rescue = rescue.or(values
            .parent()
            .filter(|parent| parent.kind() == Kind::Rescue));
        let clause = rescue.and_then(|rescue| rescue.child(1));
        let Some(clause) = clause.filter(|clause| is_rescue_modifier(cx, *clause)) else {
            return Some((node.span(), lines.join(&format!("\n{offset}"))));
        };
        let result = clause.body()?.source();
        let whole = values.parent()?.parent()?;
        if whole
            .parent()
            .is_some_and(|around| around.kind() == Kind::Def)
        {
            let lines = lines.join(&format!("\n{offset}"));
            return Some((whole.span(), format!("{lines}\nrescue\n{offset}{result}")));
        }
        let lines = lines.join(&format!("\n{inside}"));
        Some((
            whole.span(),
            format!("begin\n{inside}{lines}\n{offset}rescue\n{inside}{result}\n{offset}end"),
        ))
    }
}

/// The code for a value, which in percent syntax has no quotes of its own.
fn code_of(value: Node<'_>) -> Option<String> {
    let is_bare = value.loc(Part::Begin).is_none();
    let is_word = value.parent().is_some_and(Node::is_percent_literal);
    match value.kind() {
        Kind::Str
            if is_bare && !value.is_heredoc() && (is_word || value.source() != "__FILE__") =>
        {
            let text = value.str_value()?;
            let text = text.replace('\\', "\\\\").replace('\'', "\\'");
            Some(format!("'{text}'"))
        }
        Kind::Sym if is_bare => {
            let name = value.name()?;
            let word = name.strip_suffix(['?', '!', '=']).unwrap_or(name);
            let is_word = |c: char| c.is_ascii_alphanumeric() || c == '_';
            let is_plain = word.chars().all(is_word)
                && word.starts_with(|c: char| is_word(c) && !c.is_ascii_digit());
            // Ruby doesn't quote these either, or some of them.
            let is_unsure =
                !name.is_ascii() || name.starts_with(['@', '$']) || !name.contains(is_word);
            match is_plain {
                true => Some(format!(":{name}")),
                false if is_unsure => None,
                false => Some(format!(":{}", inspect(name))),
            }
        }
        _ => Some(value.source().to_owned()),
    }
}

/// `AssignmentSorter`: an order in which no assignment changes what a later one reads, if
/// there is one. With `own_methods`, `foo` among the values reads what `self.foo =` sets.
fn sorted<'a>(pairs: &[Pair<'a>], own_methods: bool) -> Option<Vec<Pair<'a>>> {
    if are_independent(pairs) {
        return Some(pairs.to_vec());
    }
    let is_same = |a: &Pair<'_>, b: &Pair<'_>| a.0.same_code(b.0) && a.1.same_code(b.1);
    // RuboCop has them as keys of a hash.
    let mut left: Vec<Pair<'a>> = Vec::new();
    for pair in pairs {
        if !left.iter().any(|known| is_same(known, pair)) {
            left.push(*pair);
        }
    }
    let mut order = Vec::new();
    while !left.is_empty() {
        let is_free = |pair: &Pair<'a>| {
            let mut others = left.iter().filter(|other| !is_same(other, pair));
            !others.any(|other| depends(pair.0, other.1, own_methods))
        };
        let next = left.iter().position(is_free)?;
        order.push(left.remove(next));
    }
    Some(order)
}

/// Whether no value has the name of any target, and no two pairs are the same.
fn are_independent(pairs: &[Pair<'_>]) -> bool {
    let names: Option<HashSet<&str>> = pairs.iter().map(|pair| name_set_by(pair.0)).collect();
    let Some(targets) = names else { return false };
    if targets.len() < pairs.len() && !repeated(pairs.iter().map(|pair| pair.1)).is_empty() {
        return false;
    }
    let mut read = pairs.iter().flat_map(|(_, value)| value.each_node());
    !read.any(|node| node.name().is_some_and(|name| targets.contains(name)))
}

/// `foo` for `foo = 1` and for `self.foo = 1`.
fn name_set_by(target: Node<'_>) -> Option<&str> {
    let name = target.method_name().or(target.name())?;
    Some(name.strip_suffix('=').unwrap_or(name))
}

/// `dependency?`: the value reads what the target sets.
fn depends(target: Node<'_>, value: Node<'_>, own_methods: bool) -> bool {
    let variables = [Kind::Lvar, Kind::Ivar, Kind::Cvar, Kind::Gvar, Kind::Const];
    match target.kind() {
        Kind::Lvasgn | Kind::Ivasgn | Kind::Cvasgn | Kind::Gvasgn | Kind::Casgn => value
            .each_node()
            .any(|node| node.is_any(&variables) && node.name() == target.name()),
        Kind::Send if target.is_assignment_method() => {
            let Some(on) = target.receiver() else {
                return false;
            };
            let setter = target.method_name().unwrap_or_default();
            let getter = setter.strip_suffix('=').unwrap_or(setter);
            let is_own = own_methods
                && on.kind() == Kind::SelfRef
                && value.kind() == Kind::Send
                && value.receiver().is_none()
                && !value.has_arguments()
                && value.is_method(getter)
                && setter != "[]=";
            let has_same_arguments = |call: Node<'_>| {
                let (mut theirs, mut ours) = (call.arguments(), target.arguments());
                loop {
                    match (theirs.next(), ours.next()) {
                        (None, None) => return true,
                        (Some(a), Some(b)) if a.same_code(b) => {}
                        _ => return false,
                    }
                }
            };
            is_own
                || value.each_node().any(|node| {
                    node.kind() == Kind::Send
                        && node.is_method(getter)
                        && node.receiver().is_some_and(|other| other.same_code(on))
                        && (setter != "[]=" || has_same_arguments(node))
                })
        }
        _ => false,
    }
}
