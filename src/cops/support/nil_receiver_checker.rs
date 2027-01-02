//! Whether the code around shows that a receiver isn't `nil`: RuboCop's `NilReceiverChecker`.

use super::nil_methods::nil_has;
use super::util::argument_list;
use crate::plugin::{Kind, Node, NodeId};
use std::collections::HashSet;

/// `cant_be_nil?`
pub fn cannot_be_nil(receiver: Node<'_>, nil_methods: &[String]) -> bool {
    let binding = binding_name(receiver).map(|name| (name, scope(receiver, name)));
    let mut checker = Checker {
        receiver,
        nil_methods,
        binding,
        checked: HashSet::new(),
    };
    checker.is_condition_of_if() || checker.shows(receiver.parent())
}

struct Checker<'a, 'c> {
    receiver: Node<'a>,
    /// Methods that the project gives `nil`.
    nil_methods: &'c [String],
    /// For code that can stand for something else elsewhere, and what it belongs to.
    binding: Option<(&'a str, Option<NodeId>)>,
    checked: HashSet<NodeId>,
}

impl<'a> Checker<'a, '_> {
    fn is_receiver(&self, node: Node<'a>) -> bool {
        node.same_code(self.receiver)
            && self
                .binding
                .is_none_or(|(name, place)| scope(node, name) == place)
    }

    /// `_cant_be_nil?`: looks at the node, and then at what runs before it.
    fn shows(&mut self, node: Option<Node<'a>>) -> bool {
        use Kind::*;
        let Some(node) = node else {
            return false;
        };
        if !self.checked.insert(node.id()) {
            return false;
        }
        let is_shown = match node.kind() {
            Def | Defs | Class | Module | Sclass => return false,
            Send => {
                let receiver = node.receiver();
                if receiver.is_some_and(|it| self.is_receiver(it)) {
                    let name = node.method_name().unwrap_or_default();
                    return !nil_has(name) && !self.nil_methods.iter().any(|it| it == name);
                }
                node.arguments().any(|it| self.shows(Some(it))) || self.shows(receiver)
            }
            Begin => self.shows(node.first_child()),
            If | Case => self.shows(node.condition()),
            And | Or => self.shows(node.lhs()),
            Pair => self.shows(node.key()) || self.shows(node.pair_value()),
            When => node.conditions().any(|it| self.shows(Some(it))),
            Lvasgn | Ivasgn | Cvasgn | Gvasgn | Casgn => self.shows(node.rhs()),
            _ => false,
        };
        if is_shown {
            return true;
        }
        if runs_after_siblings(node) {
            let before: Vec<Node<'a>> = node.left_siblings().collect();
            if before.into_iter().rev().any(|it| self.shows(Some(it))) {
                return true;
            }
        }
        self.shows(node.parent())
    }

    /// `sole_condition_of_parent_if?`
    fn is_condition_of_if(&self) -> bool {
        let mut child = self.receiver;
        while let Some(mut parent) = child.parent() {
            if parent.kind() == Kind::If {
                let condition = parent.condition().filter(|it| !it.is(child));
                let shows = |it: Node<'a>| self.is_receiver(it) || self.is_root_of(it);
                if !parent.is_unless() && condition.is_some_and(shows) {
                    return true;
                }
                while let Some(above) = parent.parent().filter(|_| parent.is_elsif()) {
                    parent = above;
                }
            } else if is_else_branch(parent)
                && let Some(above) = parent.parent()
            {
                parent = above;
            }
            child = parent;
        }
        false
    }

    /// The `a` of `a&.b.c`.
    fn is_root_of(&self, node: Node<'a>) -> bool {
        let mut root = node.receiver().filter(|_| node.kind() == Kind::Csend);
        while let Some(receiver) = root
            .filter(|it| it.kind().is_call())
            .and_then(Node::receiver)
        {
            root = Some(receiver);
        }
        root.is_some_and(|root| self.is_receiver(root))
    }
}

/// A variable of this name, or an `it`, may be another one in a block.
fn binding_name(node: Node<'_>) -> Option<&str> {
    let is_it = node.kind() == Kind::Send && node.is_command("it") && !node.has_arguments();
    match node.kind() {
        Kind::Lvar => node.name(),
        _ => is_it.then_some("it"),
    }
}

/// `binding_scope`: the block, method or class that the name belongs to.
fn scope(mut node: Node<'_>, name: &str) -> Option<NodeId> {
    while let Some(parent) = node.parent() {
        let is_it = match parent.kind() {
            kind if kind.is_any_block() => {
                parent.body().is_some_and(|body| body.is(node)) && binds(parent, name)
            }
            Kind::Def | Kind::Defs | Kind::Class | Kind::Module | Kind::Sclass => true,
            _ => false,
        };
        if is_it {
            return Some(parent.id());
        }
        node = parent;
    }
    None
}

fn binds(block: Node<'_>, name: &str) -> bool {
    match block.kind() {
        Kind::Block => {
            let mut parameters = block.args().into_iter().flat_map(argument_list);
            name == "it" && !block.has_arguments()
                || parameters.any(|parameter| parameter.name() == Some(name))
        }
        // Any of them makes up those before it, and none can be another block's.
        Kind::Numblock => matches!(name.as_bytes(), [b'_', b'1'..=b'9']),
        _ => name == "it",
    }
}

/// `sequentially_reached?`
fn runs_after_siblings(node: Node<'_>) -> bool {
    let is_ensured = node.parent().is_some_and(|parent| {
        parent.kind() == Kind::Ensure && parent.ensure_branch().is_some_and(|it| it.is(node))
    });
    node.kind() != Kind::Resbody
        && !is_ensured
        && (!is_else_branch(node) || node.kind() == Kind::If && !node.is_elsif())
}

fn is_else_branch(node: Node<'_>) -> bool {
    node.parent().is_some_and(|parent| {
        parent.kind() == Kind::If && parent.else_branch().is_some_and(|it| it.same_code(node))
    })
}
