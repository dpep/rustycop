use crate::cops::support::alignment::Alignment;
use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::end_keyword_alignment::check_end;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/DefEndAlignment", |config| {
        let styles = [("start_of_line", true), ("def", false)];
        Ok(DefEndAlignment {
            alignment: Alignment::new(config),
            with_line: EnforcedStyle::of(config, "EnforcedStyleAlignWith", &styles)?,
        })
    })
}

struct DefEndAlignment {
    alignment: Alignment,
    /// With the modifier in `private def a`, rather than the `def`.
    with_line: EnforcedStyle<bool>,
}

impl Cop for DefEndAlignment {
    fn interests(&self) -> Interests {
        Interests::new().kinds(Kind::ANY_DEF)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(keyword) = node.loc(Part::Keyword) else {
            return;
        };
        let modifier = outermost_modifier(node);
        let targets = match modifier.filter(|_| node.is_multiline()) {
            Some(modifier) => vec![(false, keyword), (true, modifier.span().to(keyword))],
            None => vec![(self.with_line.chosen(), keyword)],
        };
        check_end(node, &self.with_line, &targets, cx, |fixer, end, cx| {
            let base = modifier.filter(|_| self.with_line.chosen()).unwrap_or(node);
            let column = cx.column(base.span().start);
            self.alignment.align_end(fixer, end, column, cx);
        });
    }
}

/// `private` in `private memoize def a`.
fn outermost_modifier(def: Node<'_>) -> Option<Node<'_>> {
    let is_modifier = |call: &Node<'_>| call.def_modifier().is_some_and(|found| found.is(def));
    def.ancestors().take_while(is_modifier).last()
}
