//! Adapted from RuboCop's `lint/duplicate_require.rb` (MIT, Copyright (c) Bozhidar
//! Batsov).

use crate::cops::support::range_help::for_statement_removal;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, NodeId};
use std::collections::HashSet;

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/DuplicateRequire", |_| Ok(DuplicateRequire))
}

struct DuplicateRequire;

/// By the statements they are among.
#[derive(Default)]
struct Required {
    names: HashSet<(NodeId, bool, String)>,
    /// What isn't just a string, such as `require File.join(a, "b")`.
    others: Vec<(NodeId, bool, NodeId)>,
}

impl Required {
    fn add(&mut self, statements: Node<'_>, is_relative: bool, library: Node<'_>) -> bool {
        let statements = statements.id();
        if let Some(name) = library.str_value() {
            return self
                .names
                .insert((statements, is_relative, name.to_owned()));
        }
        let is_same = |other: &(NodeId, bool, NodeId)| {
            (other.0, other.1) == (statements, is_relative)
                && library.other(other.2).same_code(library)
        };
        if self.others.iter().any(is_same) {
            return false;
        }
        self.others.push((statements, is_relative, library.id()));
        true
    }
}

impl Cop for DuplicateRequire {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["require", "require_relative"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let statements = |parent: &Node<'_>| matches!(parent.kind(), Kind::Begin | Kind::Kwbegin);
        let Some(parent) = node.parent().filter(statements) else {
            return;
        };
        let is_kernel = |on: Node<'_>| on.is_global_const("Kernel");
        let mut arguments = node.arguments();
        let (Some(library), None) = (arguments.next(), arguments.next()) else {
            return;
        };
        if !node.receiver().is_none_or(is_kernel) {
            return;
        }
        let Some(method) = node.method_name() else {
            return;
        };
        let is_relative = method == "require_relative";
        if cx.state::<Required>().add(parent, is_relative, library) {
            return;
        }
        let message = format!("Duplicate `{method}` detected.");
        cx.offense_with_fix(node, message, |fixer, cx| {
            fixer.remove(for_statement_removal(cx, node));
        });
    }
}
