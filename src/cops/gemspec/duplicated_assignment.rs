//! Adapted from RuboCop's `gemspec/duplicated_assignment.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::gemspec_help::{assigned_attribute, assigned_key, gem_specification};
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
            if let Some(method) = assigned_attribute(node, specification) {
                let assignment = Assignment {
                    node,
                    method,
                    key: None,
                };
                check(&mut methods, assignment, method.to_owned(), cx);
            }
            if let Some((method, key)) = assigned_key(node, specification) {
                let assignment = Assignment {
                    node,
                    method,
                    key: Some(key),
                };
                check(
                    &mut keys,
                    assignment,
                    format!("{method}[{}]=", key.source()),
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
