use crate::cops::support::alignment::Alignment;
use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::range_help::column_offset_between;
use crate::cops::support::util::same_line;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/AccessModifierIndentation", |config| {
        let styles = [("outdent", true), ("indent", false)];
        Ok(AccessModifierIndentation {
            alignment: Alignment::new(config),
            outdents: EnforcedStyle::new(config, &styles)?,
        })
    })
}

struct AccessModifierIndentation {
    alignment: Alignment,
    outdents: EnforcedStyle<bool>,
}

impl Cop for AccessModifierIndentation {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["public", "protected", "private", "module_function"])
    }

    fn on_node<'a>(&self, modifier: Node<'a>, cx: &mut Cx<'a>) {
        let body = modifier.parent().filter(|body| body.kind() == Kind::Begin);
        let Some((body, owner)) = body.and_then(|body| Some((body, body.parent()?))) else {
            return;
        };
        let base = match owner.kind() {
            Kind::Block => owner.loc(Part::End),
            Kind::Class | Kind::Sclass | Kind::Module => owner.loc(Part::Keyword),
            _ => None,
        };
        let Some(base) = base.filter(|_| owner.body().is_some_and(|b| b.is(body))) else {
            return;
        };
        if !modifier.is_bare_access_modifier() || same_line(cx, owner, modifier) {
            return;
        }
        let offset = column_offset_between(cx, modifier, base);
        let width = self.alignment.width;
        let (style, expected, unexpected) = if self.outdents.chosen() {
            ("Outdent", 0, width)
        } else {
            ("Indent", width, 0)
        };
        if offset == expected {
            return self.outdents.correct_style_detected(cx);
        }
        let message = format!("{style} access modifiers like `{}`.", modifier.source());
        cx.offense_with_fix(modifier, message, |fixer, cx| {
            if offset == unexpected {
                self.outdents.opposite_style_detected(cx);
            } else {
                cx.no_acceptable_style();
            }
            self.alignment.shift(fixer, modifier, expected - offset, cx);
        });
    }
}
