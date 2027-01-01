use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::util::byte_at;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/BarePercentLiterals", |config| {
        let styles = [("percent_q", true), ("bare_percent", false)];
        Ok(BarePercentLiterals {
            wants_q: EnforcedStyle::new(config, &styles)?.chosen(),
        })
    })
}

struct BarePercentLiterals {
    wants_q: bool,
}

impl Cop for BarePercentLiterals {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Str, Kind::Dstr])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if byte_at(cx, node.span().start) != Some(b'%') {
            return;
        }
        let Some(begin) = node.loc(Part::Begin) else {
            return;
        };
        let Some(after) = cx.text(begin).strip_prefix('%') else {
            return;
        };
        let (rest, message) = match after.strip_prefix('Q') {
            Some(rest) if !self.wants_q => (rest, "Use `%` instead of `%Q`."),
            None if self.wants_q
                && !after.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_') =>
            {
                (after, "Use `%Q` instead of `%`.")
            }
            _ => return,
        };
        cx.offense_with_fix(begin, message, |fixer, _| {
            let percent = if self.wants_q { "%Q" } else { "%" };
            fixer.replace(begin, format!("{percent}{rest}"));
        });
    }
}
