use crate::cops::support::alignment::{Alignment, display_column};
use crate::cops::support::check_assignment::{assignments, extract_rhs};
use crate::cops::support::util::{begins_its_line, same_line};
use crate::plugin::{Cop, CopDef, Cx, Interests, Node, Part};

const MESSAGE: &str = "Indent the first line of the right-hand-side of a multi-line assignment.";

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/AssignmentIndentation", |config| {
        Ok(AssignmentIndentation {
            alignment: Alignment::new(config),
        })
    })
}

struct AssignmentIndentation {
    alignment: Alignment,
}

impl Cop for AssignmentIndentation {
    fn interests(&self) -> Interests {
        assignments().multiline()
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(value) = extract_rhs(node).filter(|&value| begins_its_line(cx, value)) else {
            return;
        };
        if node.loc(Part::Operator).is_none() {
            return;
        }
        // RuboCop goes up no further than this.
        let leftmost = node
            .parent()
            .filter(|parent| parent.is_assignment() && same_line(cx, node, *parent))
            .unwrap_or(node);
        let column = display_column(cx, leftmost) + self.alignment.width;
        self.alignment.check([value], Some(column), MESSAGE, cx);
    }
}
