use crate::cops::support::empty_lines_around_body::{BodyStyle, EmptyLinesAroundBody};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/EmptyLinesAroundBeginBody", |_config| {
        Ok(EmptyLinesAroundBeginBody(EmptyLinesAroundBody {
            kind: "`begin`",
            style: BodyStyle::NoEmptyLines,
        }))
    })
}

struct EmptyLinesAroundBeginBody(EmptyLinesAroundBody);

impl Cop for EmptyLinesAroundBeginBody {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Kwbegin])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        self.0.check(node, None, node.span().start, cx);
    }
}
