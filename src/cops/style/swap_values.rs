//! Adapted from RuboCop's `style/swap_values.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

const ASSIGNMENTS: [Kind; 5] = [
    Kind::Lvasgn,
    Kind::Ivasgn,
    Kind::Cvasgn,
    Kind::Gvasgn,
    Kind::Casgn,
];

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/SwapValues", |_| Ok(SwapValues))
}

struct SwapValues;

impl Cop for SwapValues {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&ASSIGNMENTS)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let next = |node: Node<'a>| {
            node.right_sibling()
                .filter(|next| next.is_any(&ASSIGNMENTS))
        };
        let Some(second) = next(node) else { return };
        let Some(third) = next(second) else { return };
        let is_sequence = |parent: Node<'_>| parent.is_any(&[Kind::Begin, Kind::Kwbegin]);
        if !node.parent().is_some_and(is_sequence) {
            return;
        }
        let value = |node: Node<'a>| node.rhs().map(Node::source);
        let (x, y) = (target(second), target(third));
        if value(node) != Some(&*x)
            || value(second) != Some(&*y)
            || value(third) != Some(&*target(node))
        {
            return;
        }
        let fixed = format!("{x}, {y} = {y}, {x}");
        let message = format!(
            "Replace this and assignments at lines {} and {} with `{fixed}`.",
            second.first_line(),
            third.first_line()
        );
        cx.offense_with_fix(node, message, |fixer, cx| {
            let all = node.span().to(third.span());
            // The text of a heredoc that starts before these statements.
            let mut heredocs = cx.root().into_iter().flat_map(Node::heredocs);
            let has_text = heredocs.any(|heredoc| {
                let end = heredoc.loc(Part::HeredocEnd);
                end.is_some_and(|end| all.contains(end))
            });
            if cx.comments_in(all).is_empty() && !has_text {
                fixer.replace(all, fixed);
            }
        });
    }
}

/// What is assigned to, as Ruby would name it.
fn target(node: Node<'_>) -> String {
    let is_absolute = node
        .namespace()
        .is_some_and(|scope| scope.kind() == Kind::Cbase);
    let name = match node.kind() {
        Kind::Casgn => node.const_name(),
        _ => node.name().map(str::to_owned),
    };
    let colons = if is_absolute { "::" } else { "" };
    format!("{colons}{}", name.unwrap_or_default())
}
