//! The table as text, in the format of `script/scopes/dump.rb`.

use super::{Assignment, Branch, Variable, scopes};
use crate::tree::{Ast, Node};
use std::fmt::Write;

/// Scopes in the order they end. Nodes are numbered in preorder.
pub fn dump(ast: &Ast) -> String {
    let mut out = String::new();
    for scope in scopes(ast) {
        let top = if scope.is_top_level() { " top" } else { "" };
        let body = scope.body().map_or("-".into(), id);
        let hash = scope.nodes().fold(0, |hash: u32, node| {
            hash.wrapping_mul(31).wrapping_add(node.id().index())
        });
        let _ = writeln!(
            out,
            "scope {}{top} body={body} nodes={hash}",
            id(scope.node())
        );
        for variable in scope.variables() {
            write_variable(variable, &mut out);
        }
    }
    out
}

fn write_variable(variable: Variable<'_>, out: &mut String) {
    let extent = variable.scope().extent();
    let _ = write!(out, "  {} {}", variable.name(), id(variable.declaration()));
    if let Some(outer) = variable.shadows() {
        let _ = write!(out, " shadows={}", id(outer.declaration()));
    }
    write_flags(
        &[
            ("argument", variable.is_argument()),
            ("method_argument", variable.is_method_argument()),
            ("block_argument", variable.is_block_argument()),
            ("keyword_argument", variable.is_keyword_argument()),
            ("block_local", variable.is_block_local()),
            ("captured", variable.is_captured_by_block()),
            ("used", variable.is_used()),
        ],
        out,
    );
    out.push('\n');
    for reference in variable.references() {
        let node = reference.node();
        let _ = write!(out, "    ref {}", id(node));
        write_branch(Branch::of(node, extent), out);
        write_flags(&[("implicit", !reference.is_explicit())], out);
        out.push('\n');
    }
    for assignment in variable.assignments() {
        write_assignment(assignment, out);
    }
}

fn write_assignment(assignment: Assignment<'_>, out: &mut String) {
    let _ = write!(out, "    asgn {}", id(assignment.node()));
    write_branch(assignment.branch(), out);
    if let Some(outer) = assignment.outer_node() {
        let _ = write!(out, " outer={}", id(outer));
    }
    write_flags(
        &[
            ("referenced", assignment.is_referenced()),
            ("reassigned", assignment.is_reassigned()),
            ("used", assignment.is_used()),
            ("regexp", assignment.is_regexp_capture()),
            ("exception", assignment.is_exception_assignment()),
            ("operator", assignment.is_operator_assignment()),
            ("multiple", assignment.is_multiple_assignment()),
            ("rest", assignment.is_rest_assignment()),
            ("for", assignment.is_for_assignment()),
        ],
        out,
    );
    let nodes: Vec<String> = assignment.references().map(id).collect();
    if !nodes.is_empty() {
        let _ = write!(out, " by={}", nodes.join(","));
    }
    out.push('\n');
}

/// The branches around a node, innermost first: each is the child of a control
/// structure, with a `!` if an exception can cut it short.
fn write_branch(branch: Option<Branch<'_>>, out: &mut String) {
    let Some(branch) = branch else { return };
    out.push_str(" in=");
    for (i, branch) in branch.with_ancestors().enumerate() {
        let comma = if i > 0 { "," } else { "" };
        let mark = if branch.may_run_incompletely() {
            "!"
        } else {
            ""
        };
        let _ = write!(out, "{comma}{}{mark}", id(branch.child));
    }
}

fn write_flags(flags: &[(&str, bool)], out: &mut String) {
    for (name, _) in flags.iter().filter(|(_, set)| *set) {
        out.push(' ');
        out.push_str(name);
    }
}

fn id(node: Node<'_>) -> String {
    node.id().index().to_string()
}
