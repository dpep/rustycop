//! Adapted from RuboCop's `style/while_until_modifier.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::statement_modifier::StatementModifier;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/WhileUntilModifier", |config| {
        let modifier = StatementModifier::new("Style/WhileUntilModifier", config)?;
        Ok(WhileUntilModifier { modifier })
    })
}

struct WhileUntilModifier {
    modifier: StatementModifier,
}

impl Cop for WhileUntilModifier {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::While, Kind::Until])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let is_statement =
            |body: Node<'_>| !body.kind().is_conditional() && body.kind() != Kind::Kwbegin;
        if !node.body().is_some_and(is_statement) || !self.modifier.fits_as_modifier(cx, node) {
            return;
        }
        let Some(keyword) = node.loc(Part::Keyword) else {
            return;
        };
        let name = cx.text(keyword);
        let message = format!("Favor modifier `{name}` usage when having a single-line body.");
        cx.offense_with_fix(keyword, message, |fixer, cx| {
            fixer.replace(node, self.modifier.modifier_form(cx, node));
        });
    }
}
