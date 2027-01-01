use crate::cops::support::multiline_literal_brace_layout::{BraceLayout, BraceMessages};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

const MESSAGES: BraceMessages = BraceMessages {
    same_line: "Closing method definition brace must be on the same line as the last \
                parameter when opening brace is on the same line as the first parameter.",
    new_line: "Closing method definition brace must be on the line after the last \
                parameter when opening brace is on a separate line from the first \
                parameter.",
    always_new_line: "Closing method definition brace must be on the line after the last \
                parameter.",
    always_same_line: "Closing method definition brace must be on the same line as the last \
                parameter.",
};

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/MultilineMethodDefinitionBraceLayout", |config| {
        let layout = BraceLayout::new(config, MESSAGES)?;
        Ok(MultilineMethodDefinitionBraceLayout { layout })
    })
}

struct MultilineMethodDefinitionBraceLayout {
    layout: BraceLayout,
}

impl Cop for MultilineMethodDefinitionBraceLayout {
    fn interests(&self) -> Interests {
        Interests::new().kinds(Kind::ANY_DEF)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if let Some(parameters) = node.children().find(|child| child.kind() == Kind::Args) {
            self.layout.check(parameters, cx);
        }
    }
}
