use crate::cops::support::multiline_literal_brace_layout::{BraceLayout, BraceMessages};
use crate::plugin::{Cop, CopDef, Cx, Interests, Node};

const MESSAGES: BraceMessages = BraceMessages {
    same_line: "Closing method call brace must be on the same line as the last argument when \
                opening brace is on the same line as the first argument.",
    new_line: "Closing method call brace must be on the line after the last argument when \
               opening brace is on a separate line from the first argument.",
    always_new_line: "Closing method call brace must be on the line after the last argument.",
    always_same_line: "Closing method call brace must be on the same line as the last argument.",
};

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/MultilineMethodCallBraceLayout", |config| {
        let layout = BraceLayout::new(config, MESSAGES)?;
        Ok(MultilineMethodCallBraceLayout { layout })
    })
}

struct MultilineMethodCallBraceLayout {
    layout: BraceLayout,
}

impl Cop for MultilineMethodCallBraceLayout {
    fn interests(&self) -> Interests {
        Interests::new().multiline().every_call()
    }

    fn on_node<'a>(&self, call: Node<'a>, cx: &mut Cx<'a>) {
        self.layout.check(call, cx);
    }
}
