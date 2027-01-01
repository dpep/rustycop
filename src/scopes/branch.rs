//! Which code belongs to a scope, and which of it runs only sometimes.
//!
//! Adapted from RuboCop's `variable_force/scope.rb` and `variable_force/branch.rb`
//! (MIT, Copyright (c) Bozhidar Batsov).

use crate::source::Span;
use crate::tree::{Kind, Node, Slot};

/// The node that opens a scope.
#[derive(Clone, Copy)]
pub(super) struct Extent<'a> {
    pub(super) node: Node<'a>,
    /// The file's outermost code, unless that is itself a method, class or block.
    pub(super) is_top_level: bool,
}

/// The kinds that open a scope.
pub(super) fn opens_scope(kind: Kind) -> bool {
    use Kind::*;
    kind.is_any_block() || matches!(kind, Class | Sclass | Module | Def | Defs)
}

impl<'a> Extent<'a> {
    /// Whether a node's nearest scope is this one. A block's call, and the name
    /// of a class or module, belong to the scope around it.
    pub(super) fn includes(self, node: Node<'a>) -> bool {
        if (node.is(self.node) && !self.is_top_level) || node.contains(self.node) {
            return false;
        }
        match node.parent() {
            None => true,
            Some(parent) if parent.is(self.node) => !is_outside_child(parent, node),
            Some(parent) => !opens_scope(parent.kind()) || is_outside_child(parent, node),
        }
    }
}

/// The children of a scope's node that belong to the scope around it. RuboCop
/// leaves out the calls of `numblock` and `itblock`.
fn is_outside_child(parent: Node<'_>, child: Node<'_>) -> bool {
    match parent.kind() {
        Kind::Defs | Kind::Module | Kind::Sclass | Kind::Block => is_first(parent, child),
        Kind::Class => !is(parent.body(), child),
        _ => false,
    }
}

fn is_first(parent: Node<'_>, child: Node<'_>) -> bool {
    is(parent.first_child(), child)
}

fn is(node: Option<Node<'_>>, other: Node<'_>) -> bool {
    node.is_some_and(|node| node.is(other))
}

/// Code that its parent, a control structure, may or may not run.
#[derive(Clone, Copy)]
pub(super) struct Branch<'a> {
    pub(super) child: Node<'a>,
    pub(super) scope: Extent<'a>,
}

impl<'a> Branch<'a> {
    /// The innermost branch around a node, within the scope.
    pub(super) fn of(node: Node<'a>, scope: Extent<'a>) -> Option<Self> {
        let mut child = node;
        loop {
            let parent = child.parent()?;
            if !scope.includes(child) {
                return None;
            }
            if is_conditional(parent, child) {
                return Some(Self { child, scope });
            }
            child = parent;
        }
    }

    pub(super) fn parent(self) -> Option<Self> {
        Self::of(self.control_node()?, self.scope)
    }

    /// This branch, then the ones around it.
    pub(super) fn with_ancestors(self) -> impl Iterator<Item = Self> {
        std::iter::successors(Some(self), |branch| branch.parent())
    }

    /// The `if`, `case` and so on.
    pub(super) fn control_node(self) -> Option<Node<'a>> {
        self.child.parent()
    }

    pub(super) fn is(self, other: Self) -> bool {
        self.child.is(other.child)
    }

    /// An exception can end the body of a `begin` anywhere, and continue in
    /// another branch.
    pub(super) fn may_run_incompletely(self) -> bool {
        self.control_node().is_some_and(|control| {
            matches!(control.kind(), Kind::Rescue | Kind::Ensure)
                && is(main_body(control), self.child)
        })
    }

    /// Whether only one of the two can run.
    pub(super) fn excludes(self, other: Self) -> bool {
        for branch in self.with_ancestors() {
            if branch.may_run_incompletely() {
                return false;
            }
            let shares_control = |other: &Self| match (branch.control_node(), other.control_node())
            {
                (Some(ours), Some(theirs)) => ours.is(theirs),
                _ => false,
            };
            if let Some(other) = other.with_ancestors().find(shares_control) {
                return !branch.is(other);
            }
        }
        false
    }

    /// An exception in this branch can lead to the other node, past the rest of
    /// this branch.
    pub(super) fn may_skip_to(self, node: Node<'a>) -> bool {
        self.with_ancestors().skip(1).any(|outer| {
            outer.may_run_incompletely()
                && !covers(outer.child, node)
                && outer
                    .control_node()
                    .is_some_and(|control| control.kind() == Kind::Rescue || covers(control, node))
        })
    }
}

/// The code before the first `rescue` or `ensure`.
fn main_body(node: Node<'_>) -> Option<Node<'_>> {
    match node.slots().next() {
        Some(Slot::Node(body)) => Some(body),
        _ => None,
    }
}

/// Whether reaching `parent` may leave `child` out. RuboCop says so of each part of
/// a `rescue`, its main body included.
fn is_conditional(parent: Node<'_>, child: Node<'_>) -> bool {
    use Kind::*;
    match parent.kind() {
        If | While | Until | WhilePost | UntilPost | And | Or | AndAsgn | OrAsgn | OpAsgn => {
            !is_first(parent, child)
        }
        Case | CaseMatch => !is(parent.condition(), child),
        For => is(parent.body(), child),
        Rescue => true,
        Ensure => !is(parent.ensure_branch(), child),
        _ => false,
    }
}

/// Whether the source of one node is within the other's. That differs from being
/// below it in the tree: a heredoc's body lies outside the code around its opening.
pub(super) fn covers(container: Node<'_>, node: Node<'_>) -> bool {
    container.is(node) || strictly_contains(container.span(), node.span())
}

/// The parser gem's `Range#contains?`, which is false for equal ranges.
fn strictly_contains(outer: Span, inner: Span) -> bool {
    if inner.is_empty() {
        return outer.start < inner.start && inner.end < outer.end;
    }
    outer.contains(inner) && outer != inner
}
