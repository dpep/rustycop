use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::util::byte_at;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/PercentQLiterals", |config| {
        let styles = [("lower_case_q", false), ("upper_case_q", true)];
        Ok(PercentQLiterals {
            wants_capital: EnforcedStyle::new(config, &styles)?.chosen(),
        })
    })
}

struct PercentQLiterals {
    wants_capital: bool,
}

impl Cop for PercentQLiterals {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Str])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if byte_at(cx, node.span().start) != Some(b'%') {
            return;
        }
        let code = node.source();
        let (wrong, right, message) = if self.wants_capital {
            ("%q", "%Q", "Use `%Q` instead of `%q`.")
        } else {
            let message = "Do not use `%Q` unless interpolation is needed. Use `%q`.";
            ("%Q", "%q", message)
        };
        let Some(rest) = code.strip_prefix(wrong) else {
            return;
        };
        // A word of a percent array can look the same.
        let Some(begin) = node.loc(Part::Begin) else {
            return;
        };
        let corrected = format!("{right}{rest}");
        let has_same_value = cx
            .parse(corrected.as_str())
            .is_some_and(|ast| ast.root().is_some_and(|root| root.value() == node.value()));
        if has_same_value {
            cx.offense_with_fix(begin, message, |fixer, _| fixer.replace(node, corrected));
        }
    }
}
