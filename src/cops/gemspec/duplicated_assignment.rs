//! Adapted from RuboCop's `gemspec/duplicated_assignment.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::gemspec_help::gem_specification;
use crate::cops::support::range_help::columns_on_first_line;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Gemspec/DuplicatedAssignment", |_config| {
        Ok(DuplicatedAssignment)
    })
}

struct DuplicatedAssignment;

impl Cop for DuplicatedAssignment {
    fn interests(&self) -> Interests {
        Interests::new()
    }

    fn on_start(&self, cx: &mut Cx<'_>) {
        let Some(root) = cx.root() else {
            return;
        };
        let specification = root.each_node().find_map(gem_specification);
        let mut methods: Vec<Assignment<'_>> = Vec::new();
        let mut keys: Vec<Assignment<'_>> = Vec::new();
        for node in root.each_node().filter(|it| it.kind() == Kind::Send) {
            let (Some(receiver), Some(method)) = (node.receiver(), node.method_name()) else {
                continue;
            };
            let is_specification = |it: Node<'_>| {
                it.kind() == Kind::Lvar
                    && (it.name() == specification || matches!(it.name(), Some("_1" | "it")))
            };
            if is_specification(receiver) && node.is_assignment_method() {
                let name = method.to_owned();
                check(
                    &mut methods,
                    Assignment {
                        node,
                        method,
                        key: None,
                    },
                    name,
                    cx,
                );
            }
            let is_attribute = receiver.kind() == Kind::Send
                && !receiver.has_arguments()
                && receiver.receiver().is_some_and(is_specification);
            let key = node
                .first_argument()
                .filter(|key| method == "[]=" && node.arguments().count() == 2 && key.is_literal());
            if let (true, Some(key), Some(method)) = (is_attribute, key, receiver.method_name()) {
                let name = format!("{method}[{}]=", key.source());
                check(
                    &mut keys,
                    Assignment {
                        node,
                        method,
                        key: Some(key),
                    },
                    name,
                    cx,
                );
            }
        }
    }
}

/// `s.name = a` or `s.metadata[key] = a`.
struct Assignment<'a> {
    node: Node<'a>,
    method: &'a str,
    key: Option<Node<'a>>,
}

fn check<'a>(
    before: &mut Vec<Assignment<'a>>,
    assignment: Assignment<'a>,
    name: String,
    cx: &mut Cx<'a>,
) {
    let specification = |it: &Assignment<'a>| {
        it.node
            .ancestors()
            .find(|it| gem_specification(*it).is_some())
    };
    let first = before.iter().find(|it| {
        it.method == assignment.method
            && is_same(it.key, assignment.key)
            && is_same(specification(it), specification(&assignment))
    });
    let Some(first) = first else {
        before.push(assignment);
        return;
    };
    let line = first.node.first_line();
    let message = format!("`{name}` method calls already given on line {line} of the gemspec.");
    cx.offense(columns_on_first_line(cx, assignment.node), message);
}

fn is_same(a: Option<Node<'_>>, b: Option<Node<'_>>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => a.same_code(b),
        (None, None) => true,
        _ => false,
    }
}
