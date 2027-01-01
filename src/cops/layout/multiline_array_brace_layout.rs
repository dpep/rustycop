use crate::cops::support::multiline_literal_brace_layout::{BraceLayout, BraceMessages};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

const MESSAGES: BraceMessages = BraceMessages {
    same_line: "The closing array brace must be on the same line as the last array \
                element when the opening brace is on the same line as the first array \
                element.",
    new_line: "The closing array brace must be on the line after the last array element \
                when the opening brace is on a separate line from the first array \
                element.",
    always_new_line: "The closing array brace must be on the line after the last array \
                element.",
    always_same_line: "The closing array brace must be on the same line as the last array \
                element.",
};

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/MultilineArrayBraceLayout", |config| {
        let layout = BraceLayout::new(config, MESSAGES)?;
        Ok(MultilineArrayBraceLayout { layout })
    })
}

struct MultilineArrayBraceLayout {
    layout: BraceLayout,
}

impl Cop for MultilineArrayBraceLayout {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Array])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        self.layout.check(node, cx);
    }
}
