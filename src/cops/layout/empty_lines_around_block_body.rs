use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::empty_lines_around_body::{
    BodyStyle, EmptyLinesAroundBody, end_of_block_opening,
};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/EmptyLinesAroundBlockBody", |config| {
        let styles = [
            ("empty_lines", BodyStyle::EmptyLines),
            ("no_empty_lines", BodyStyle::NoEmptyLines),
        ];
        Ok(EmptyLinesAroundBlockBody(EmptyLinesAroundBody {
            kind: "block",
            style: EnforcedStyle::new(config, &styles)?.chosen(),
        }))
    })
}

struct EmptyLinesAroundBlockBody(EmptyLinesAroundBody);

impl Cop for EmptyLinesAroundBlockBody {
    fn interests(&self) -> Interests {
        Interests::new().multiline().kinds(Kind::ANY_BLOCK)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if let Some(opening) = end_of_block_opening(node) {
            self.0.check(node, node.body(), opening, cx);
        }
    }
}
