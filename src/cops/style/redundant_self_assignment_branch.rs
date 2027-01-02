//! Adapted from RuboCop's `style/redundant_self_assignment_branch.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::rescue_node::is_rescue_modifier;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/RedundantSelfAssignmentBranch", |_| {
        Ok(RedundantSelfAssignmentBranch)
    })
}

struct RedundantSelfAssignmentBranch;

impl Cop for RedundantSelfAssignmentBranch {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Lvasgn])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(value) = node.rhs().filter(|it| it.kind() == Kind::If) else {
            return;
        };
        let (yes, no) = (value.if_branch(), value.else_branch());
        if [yes, no].into_iter().flatten().any(has_statements) || no.is_some_and(Node::is_elsif) {
            return;
        }
        let is_itself = |it: &Node<'_>| node.name() == Some(it.source());
        let (redundant, other, keyword) = if let Some(yes) = yes.filter(is_itself) {
            (yes, no, "unless")
        } else if let Some(no) = no.filter(is_itself) {
            (no, yes, "if")
        } else {
            return;
        };
        if !is_statement(node, cx) {
            return;
        }
        cx.offense_with_fix(
            redundant,
            "Remove the self-assignment branch.",
            |fixer, cx| {
                let condition = value.condition().map_or("", Node::source);
                let assigned = other.map_or("nil", Node::source);
                let mut code = format!("{assigned} {keyword} {condition}");
                if let Some(other) = other
                    && let Some(end) = other.loc(Part::HeredocEnd)
                {
                    code += cx.text(Span::new(other.span().end, end.end));
                }
                fixer.replace(value, code);
            },
        );
    }
}

/// `multiple_statements?`, which takes one in parentheses for several
fn has_statements(branch: Node<'_>) -> bool {
    branch.kind() == Kind::Begin && branch.first_child().is_some()
}

/// `statement?`: a modifier can follow it.
fn is_statement(node: Node<'_>, cx: &Cx<'_>) -> bool {
    use Kind::*;
    let Some(parent) = node.parent() else {
        return true;
    };
    let is_node = |it: Option<Node<'_>>| it.is_some_and(|it| it.is(node));
    match parent.kind() {
        Kwbegin | Def | Defs | Block | Numblock | Itblock | Class | Module | Sclass | Rescue
        | Ensure => true,
        Begin => parent.loc(Part::Begin).is_none(),
        Resbody => !is_rescue_modifier(cx, parent),
        If => !parent.is_ternary() && !is_node(parent.condition()),
        When | InPattern | While | Until | For => is_node(parent.body()),
        Case | CaseMatch => is_node(parent.else_branch()),
        _ => false,
    }
}
