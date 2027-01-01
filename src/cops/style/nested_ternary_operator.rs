use crate::cops::support::ignored_node::{ignore_node, is_part_of_ignored_node};
use crate::cops::support::range_help::{Space, with_surrounding_space};
use crate::plugin::{Cop, CopDef, Cx, Fixer, Interests, Kind, Node, Part};

const MESSAGE: &str =
    "Ternary operators must not be nested. Prefer `if` or `else` constructs instead.";

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/NestedTernaryOperator", |_| Ok(NestedTernaryOperator))
}

struct NestedTernaryOperator;

impl Cop for NestedTernaryOperator {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::If])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if !node.is_ternary() {
            return;
        }
        for nested in node.descendants().filter(|nested| nested.is_ternary()) {
            cx.offense_with_fix(nested, MESSAGE, |fixer, cx| {
                if is_part_of_ignored_node(cx, node) || node.descendants().any(Node::is_heredoc) {
                    return;
                }
                correct(fixer, node, cx);
                ignore_node(cx, node);
            });
        }
    }
}

/// Makes the outer one an `if`.
fn correct<'a>(fixer: &mut Fixer, node: Node<'a>, cx: &Cx<'a>) {
    let space = Space {
        whitespace: true,
        ..Space::default()
    };
    for (part, text) in [(Part::Question, "\n"), (Part::Colon, "\nelse\n")] {
        if let Some(at) = node.loc(part) {
            fixer.replace(with_surrounding_space(cx, at, space), text);
        }
    }
    if let Some(branch) = node.if_branch()
        && branch.kind() == Kind::Begin
        && branch.loc_is(Part::Begin, "(")
    {
        for part in [Part::Begin, Part::End] {
            if let Some(at) = branch.loc(part) {
                fixer.remove(at);
            }
        }
    }
    if would_be_a_modifier(node) {
        fixer.wrap(node, "(if ", "\nend)");
    } else {
        fixer.wrap(node, "if ", "\nend");
    }
}

/// An `if` right after `return`, `not` or `defined?`, or as the first argument of a
/// call without parentheses.
fn would_be_a_modifier(node: Node<'_>) -> bool {
    use Kind::*;
    let Some(parent) = node.parent() else {
        return false;
    };
    match parent.kind() {
        Return | Break | Next => true,
        Send | Csend | Super | Yield | Defined => {
            let is_first = || parent.first_argument().is_some_and(|first| first.is(node));
            !parent.is_parenthesized() && (parent.is_prefix_not() || is_first())
        }
        _ => false,
    }
}
