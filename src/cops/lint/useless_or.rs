//! Adapted from RuboCop's `lint/useless_or.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/UselessOr", |_| Ok(UselessOr))
}

struct UselessOr;

impl Cop for UselessOr {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Or])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if let Some(left) = node.lhs().filter(|it| is_always_truthy(*it)) {
            report(node, left, cx);
        } else if let Some(right) = node.rhs().filter(|it| is_always_truthy(*it)) {
            let parent = node.parent();
            let around = match parent {
                Some(begin) if begin.kind() == Kind::Begin => begin.parent(),
                _ => parent,
            };
            if let Some(around) = around.filter(|it| it.kind() == Kind::Or) {
                report(around, right, cx);
            }
        }
    }
}

fn report<'a>(or: Node<'a>, truthy: Node<'a>, cx: &mut Cx<'a>) {
    let (Some(operator), Some(left), Some(right)) = (or.loc(Part::Operator), or.lhs(), or.rhs())
    else {
        return;
    };
    let message = format!(
        "`{}` will never evaluate because `{}` always returns a truthy value.",
        right.source(),
        truthy.source()
    );
    cx.offense_with_fix(operator.to(right.span()), message, |fixer, _| {
        fixer.replace(or, left.source());
    });
}

fn is_always_truthy(node: Node<'_>) -> bool {
    node.kind() == Kind::Send
        && node
            .method_name()
            .is_some_and(|it| CONVERSIONS.contains(&it))
        && !node.has_arguments()
}

const CONVERSIONS: [&str; 14] = [
    "to_a",
    "to_c",
    "to_d",
    "to_i",
    "to_f",
    "to_h",
    "to_r",
    "to_s",
    "to_sym",
    "intern",
    "inspect",
    "hash",
    "object_id",
    "__id__",
];
