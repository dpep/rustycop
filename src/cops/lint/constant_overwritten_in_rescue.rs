//! Adapted from RuboCop's `lint/constant_overwritten_in_rescue.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/ConstantOverwrittenInRescue", |_| {
        Ok(ConstantOverwrittenInRescue)
    })
}

struct ConstantOverwrittenInRescue;

impl Cop for ConstantOverwrittenInRescue {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Resbody])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let constant = node
            .exception_variable()
            .filter(|it| it.kind() == Kind::Casgn && node.exceptions().is_empty());
        if let Some(constant) = constant
            && node.body().is_none()
            && let (Some(keyword), Some(arrow)) = (node.loc(Part::Keyword), node.loc(Part::Assoc))
        {
            let message = format!("`{}` is overwritten by `rescue =>`.", constant.source());
            cx.offense_with_fix(arrow, message, |fixer, _| {
                fixer.remove(Span::new(keyword.end, arrow.end));
            });
        }
    }
}
