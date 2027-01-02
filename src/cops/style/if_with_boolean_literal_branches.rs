//! Adapted from RuboCop's `style/if_with_boolean_literal_branches.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::allowed_methods::AllowedMethods;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/IfWithBooleanLiteralBranches", |config| {
        Ok(IfWithBooleanLiteralBranches {
            allowed: AllowedMethods::new(config),
        })
    })
}

struct IfWithBooleanLiteralBranches {
    allowed: AllowedMethods,
}

impl Cop for IfWithBooleanLiteralBranches {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::If])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let (Some(condition), Some(branch), Some(other)) =
            (node.condition(), node.if_branch(), node.else_branch())
        else {
            return;
        };
        let is_opposite = match (branch.kind(), other.kind()) {
            (Kind::True, Kind::False) => node.is_unless(),
            (Kind::False, Kind::True) => !node.is_unless(),
            _ => return,
        };
        if node.parent().is_some_and(Node::is_elsif) || !self.returns_boolean(condition) {
            return;
        }
        let (at, message) = match node.loc(Part::Keyword) {
            Some(keyword) if node.is_elsif() => (
                keyword,
                "Use `else` instead of redundant `elsif` with boolean literal branches.".into(),
            ),
            Some(keyword) => (
                keyword,
                format!(
                    "Remove redundant `{}` with boolean literal branches.",
                    cx.text(keyword)
                ),
            ),
            None => (
                Span::new(condition.span().end, node.span().end),
                "Remove redundant ternary operator with boolean literal branches.".into(),
            ),
        };
        cx.offense_with_fix(at, message, |fixer, cx| {
            let source = condition.source();
            let replacement = match is_opposite {
                true if needs_parentheses(condition) => format!("!({source})"),
                true => format!("!{source}"),
                false => source.to_owned(),
            };
            if node.is_elsif() {
                let indentation = " ".repeat(cx.column(branch.span().start) as usize);
                fixer.insert_before(node, "else\n");
                fixer.replace(node, format!("{indentation}{replacement}"));
            } else {
                fixer.replace(node, replacement);
            }
        });
    }
}

impl IfWithBooleanLiteralBranches {
    /// `return_boolean_value?`
    fn returns_boolean(&self, condition: Node<'_>) -> bool {
        let is_boolean =
            |it: Option<Node<'_>>| it.is_some_and(|condition| self.returns_boolean(condition));
        match condition.kind() {
            Kind::Begin => is_boolean(condition.first_child()),
            Kind::Or => is_boolean(condition.lhs()) && is_boolean(condition.rhs()),
            Kind::And => is_boolean(condition.rhs()),
            Kind::Send => {
                let name = condition.method_name().unwrap_or_default();
                !self.allowed.allow(name)
                    && (condition.is_comparison_method()
                        || condition.is_predicate_method()
                        || is_double_negation(condition))
            }
            _ => false,
        }
    }
}

fn is_double_negation(node: Node<'_>) -> bool {
    let is_negation =
        |it: Node<'_>| it.kind() == Kind::Send && it.is_method("!") && !it.has_arguments();
    is_negation(node) && node.receiver().is_some_and(is_negation)
}

fn needs_parentheses(condition: Node<'_>) -> bool {
    condition.is_any(&[Kind::And, Kind::Or])
        || condition.kind() == Kind::Send && condition.is_comparison_method()
}
