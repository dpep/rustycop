//! Adapted from RuboCop's `style/empty_lambda_parameter.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/EmptyLambdaParameter", |_config| {
        Ok(EmptyLambdaParameter)
    })
}

struct EmptyLambdaParameter;

impl Cop for EmptyLambdaParameter {
    fn interests(&self) -> Interests {
        Interests::new().blocks_of(&["lambda"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(call) = node.send_node().filter(|call| call.is_lambda_literal()) else {
            return;
        };
        let args = node
            .args()
            .filter(|args| node.kind() == Kind::Block && args.has_span());
        let Some(args) = args.filter(|args| args.first_child().is_none()) else {
            return;
        };
        let message = "Omit parentheses for the empty lambda parameters.";
        cx.offense_with_fix(args, message, |fixer, _| {
            fixer.remove(Span::new(call.span().end, args.span().end));
        });
    }
}
