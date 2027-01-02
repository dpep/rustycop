//! Adapted from RuboCop's `style/keyword_parameters_order.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::parentheses::has_parentheses;
use crate::cops::support::range_help::{
    Side, Space, arguments, with_surrounding_comma, with_surrounding_space,
};
use crate::plugin::{Cop, CopDef, Cx, Fixer, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/KeywordParametersOrder", |_config| {
        Ok(KeywordParametersOrder)
    })
}

struct KeywordParametersOrder;

impl Cop for KeywordParametersOrder {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Kwoptarg])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let required = node.right_siblings().filter(|it| it.kind() == Kind::Kwarg);
        let required: Vec<Node<'a>> = required.collect();
        if required.is_empty() {
            return;
        }
        let message = "Place optional keyword parameters at the end of the parameters list.";
        cx.offense_with_fix(node, message, |fixer, cx| {
            let takes = |it: &Node<'_>| it.kind().is_any_def() || it.kind() == Kind::Block;
            let Some(owner) = node.ancestors().find(takes) else {
                return;
            };
            let has_comment = arguments(owner).is_some_and(|all| {
                (cx.line(all.start)..=cx.line(all.end)).any(|it| cx.comment_on_line(it).is_some())
            });
            let mut optional = owner.arguments().filter(|it| it.kind() == Kind::Kwoptarg);
            if has_comment || !optional.next().is_some_and(|first| first.same_code(node)) {
                return;
            }
            reorder(fixer, node, owner, &required, cx);
        });
    }
}

fn reorder(fixer: &mut Fixer, node: Node<'_>, owner: Node<'_>, required: &[Node<'_>], cx: &Cx<'_>) {
    let code: String = required.iter().flat_map(|it| [it.source(), ", "]).collect();
    fixer.insert_before(node, code);
    let ends_in_required = owner
        .last_argument()
        .is_some_and(|it| it.kind() == Kind::Kwarg);
    if owner.kind() != Kind::Block && ends_in_required && !owner.args().is_some_and(has_parentheses)
    {
        // What is left ends in a comma, or the body would follow the last parameter.
        let optional = owner.arguments().filter(|it| it.kind() == Kind::Kwoptarg);
        if let Some(last) = optional.last() {
            fixer.insert_after(last, "\n");
        }
    }
    for &parameter in required {
        let before = Space {
            side: Side::Left,
            whitespace: true,
            ..Space::default()
        };
        let after = Space {
            side: Side::Right,
            ..Space::default()
        };
        let at = with_surrounding_space(cx, parameter.span(), before);
        let at = with_surrounding_space(cx, at, after);
        fixer.remove(with_surrounding_comma(cx, at, Side::Left));
    }
}
