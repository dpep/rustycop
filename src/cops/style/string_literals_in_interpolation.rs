use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::string_literals_help::{Quotes, is_inside_interpolation};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/StringLiteralsInInterpolation", |config| {
        Ok(StringLiteralsInInterpolation(Quotes::enforced(config)?))
    })
}

struct StringLiteralsInInterpolation(EnforcedStyle<Quotes>);

impl Cop for StringLiteralsInInterpolation {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Str])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if node.loc(Part::Begin).is_none() {
            return;
        }
        let quotes = self.0.chosen();
        if !quotes.are_wrong_for(node.source()) || !is_inside_interpolation(node) {
            self.0.correct_style_detected(cx);
            return;
        }
        let message = match quotes {
            Quotes::Single => "Prefer single-quoted strings inside interpolations.",
            Quotes::Double => "Prefer double-quoted strings inside interpolations.",
        };
        cx.offense_with_fix(node, message, |fixer, cx| {
            self.0.opposite_style_detected(cx);
            quotes.correct(fixer, node);
        });
    }
}
