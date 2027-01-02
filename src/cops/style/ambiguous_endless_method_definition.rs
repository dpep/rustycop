//! Adapted from RuboCop's `style/ambiguous_endless_method_definition.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::endless_method_rewriter::EndlessMethodRewriter;
use crate::cops::support::heredoc;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/AmbiguousEndlessMethodDefinition", |config| {
        Ok(AmbiguousEndlessMethodDefinition {
            rewriter: EndlessMethodRewriter::new(config),
        })
    })
    .min_ruby(3, 0)
}

struct AmbiguousEndlessMethodDefinition {
    rewriter: EndlessMethodRewriter,
}

impl Cop for AmbiguousEndlessMethodDefinition {
    fn interests(&self) -> Interests {
        Interests::new().kinds(Kind::ANY_DEF)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(around) = node.parent().filter(|it| is_ambiguous(*it)) else {
            return;
        };
        let has_heredoc = || {
            let body = node.body();
            body.is_some_and(|it| heredoc::ends_of(it).next().is_some())
        };
        let Some(keyword) = around.keyword().or(around.operator()) else {
            return;
        };
        if !node.is_endless() || has_heredoc() {
            return;
        }
        let message = format!("Avoid using `{keyword}` statements with endless methods.");
        cx.offense_with_fix(around, message, |fixer, cx| {
            self.rewriter.correct_to_multiline(fixer, node, cx);
        });
    }
}

/// `ambiguous_endless_method_body`, with an operator or a modifier after the method
fn is_ambiguous(node: Node<'_>) -> bool {
    use Kind::*;
    let is_method = |place| {
        let inside: Option<Node<'_>> = node.place(place);
        inside.is_some_and(|it| it.kind().is_any_def())
    };
    match node.kind() {
        And | Or => is_method(0),
        If => node.is_modifier_form() && (is_method(1) || is_method(2)),
        While | Until => node.is_modifier_form() && is_method(1),
        _ => false,
    }
}
