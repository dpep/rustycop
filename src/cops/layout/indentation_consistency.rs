use crate::cops::support::alignment::{Alignment, display_column};
use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

const MESSAGE: &str = "Inconsistent indentation detected.";
const WIDTH: &str = "Layout/IndentationWidth";

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/IndentationConsistency", |config| {
        let styles = [("normal", false), ("indented_internal_methods", true)];
        Ok(IndentationConsistency {
            alignment: Alignment::new(config),
            by_section: EnforcedStyle::new(config, &styles)?.chosen(),
            width_is_checked: config.is_enabled(WIDTH),
        })
    })
}

struct IndentationConsistency {
    alignment: Alignment,
    /// What follows `private` may be indented differently from what precedes it.
    by_section: bool,
    width_is_checked: bool,
}

impl Cop for IndentationConsistency {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Begin, Kind::Kwbegin])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let mut children = node.children();
        let (Some(first), Some(_)) = (children.next(), children.next()) else {
            return;
        };
        if !self.by_section {
            let items = node.children().filter(|c| !c.is_bare_access_modifier());
            let column = base_column(node, first, cx);
            let column = column.or_else(|| self.governed_column(items.clone(), cx));
            return self.alignment.check(items, column, MESSAGE, cx);
        }
        let mut items = node.children().peekable();
        while items.peek().is_some() {
            let section = items.by_ref();
            let section: Vec<_> = section
                .take_while(|c| !c.is_bare_access_modifier())
                .collect();
            let column = self.governed_column(section.iter().copied(), cx);
            self.alignment.check(section, column, MESSAGE, cx);
        }
    }
}

impl IndentationConsistency {
    /// Where a directive turns `Layout/IndentationWidth` off for the first item, the
    /// first one that has to have the right width is the one to follow.
    fn governed_column<'a>(
        &self,
        mut items: impl Iterator<Item = Node<'a>>,
        cx: &Cx<'a>,
    ) -> Option<i64> {
        let is_checked = |item: &Node<'a>| !cx.is_disabled_at(WIDTH, item.first_line());
        if !self.width_is_checked || items.next().is_none_or(|first| is_checked(&first)) {
            return None;
        }
        items.find(is_checked).map(|item| display_column(cx, item))
    }
}

/// An access modifier's column, if the code starts with one that is indented.
fn base_column(node: Node<'_>, first: Node<'_>, cx: &Cx<'_>) -> Option<i64> {
    if !first.is_bare_access_modifier() {
        return None;
    }
    let column = display_column(cx, first);
    let is_indented = |parent| column > display_column(cx, parent);
    node.parent().is_none_or(is_indented).then_some(column)
}
