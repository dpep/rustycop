use crate::cops::support::multiline_literal_brace_layout::{BraceLayout, BraceMessages};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

const MESSAGES: BraceMessages = BraceMessages {
    same_line: "Closing hash brace must be on the same line as the last hash element \
                when opening brace is on the same line as the first hash element.",
    new_line: "Closing hash brace must be on the line after the last hash element when \
                opening brace is on a separate line from the first hash element.",
    always_new_line: "Closing hash brace must be on the line after the last hash element.",
    always_same_line: "Closing hash brace must be on the same line as the last hash element.",
};

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/MultilineHashBraceLayout", |config| {
        let layout = BraceLayout::new(config, MESSAGES)?;
        Ok(MultilineHashBraceLayout { layout })
    })
}

struct MultilineHashBraceLayout {
    layout: BraceLayout,
}

impl Cop for MultilineHashBraceLayout {
    fn interests(&self) -> Interests {
        Interests::new().multiline().kinds(&[Kind::Hash])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        self.layout.check(node, cx);
    }
}
