//! Adapted from RuboCop's `style/if_unless_modifier_of_if_unless.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/IfUnlessModifierOfIfUnless", |_config| {
        Ok(IfUnlessModifierOfIfUnless)
    })
}

struct IfUnlessModifierOfIfUnless;

impl Cop for IfUnlessModifierOfIfUnless {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::If])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if !node.is_modifier_form() {
            return;
        }
        let Some(body) = node.body().filter(|body| body.kind() == Kind::If) else {
            return;
        };
        let (Some(keyword), Some(condition)) = (node.loc(Part::Keyword), node.condition()) else {
            return;
        };
        let name = cx.text(keyword);
        let message = format!("Avoid modifier `{name}` after another conditional.");
        cx.offense_with_fix(keyword, message, |fixer, _| {
            fixer.wrap(body, format!("{name} {}\n", condition.source()), "\nend");
            fixer.remove(Span::new(body.span().end, condition.span().end));
        });
    }
}
