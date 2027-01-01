use crate::cops::support::statement_modifier::StatementModifier;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

const NAME: &str = "Style/WhileUntilModifier";

pub(crate) fn def() -> CopDef {
    CopDef::new(NAME, |config| {
        let modifier = StatementModifier::new(NAME, config)?;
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
        let (Some(keyword), Some(body)) = (node.loc(Part::Keyword), node.body()) else {
            return;
        };
        if body.kind().is_conditional()
            || body.kind() == Kind::Kwbegin
            || !self.modifier.fits_as_modifier(cx, node)
        {
            return;
        }
        let message = format!(
            "Favor modifier `{}` usage when having a single-line body.",
            cx.text(keyword)
        );
        cx.offense_with_fix(keyword, message, |fixer, cx| {
            fixer.replace(node, self.modifier.modifier_form(cx, node));
        });
    }
}
