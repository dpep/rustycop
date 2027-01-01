use crate::cops::support::check_assignment::{assignments, extract_rhs};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/AmbiguousAssignment", |_config| {
        Ok(AmbiguousAssignment)
    })
}

struct AmbiguousAssignment;

impl Cop for AmbiguousAssignment {
    fn interests(&self) -> Interests {
        assignments().kinds(&[Kind::Csend])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let (Some(operator), Some(value)) = (node.loc(Part::Operator), extract_rhs(node)) else {
            return;
        };
        let start = value.span().start;
        if operator.end != start {
            return;
        }
        let meant = match cx.source().text().as_bytes()[start as usize] {
            b'-' => "-=",
            b'+' => "+=",
            b'*' => "*=",
            b'!' => "!=",
            _ => return,
        };
        let at = Span::new(start - 1, start + 1);
        let message = format!("Suspicious assignment detected. Did you mean `{meant}`?");
        cx.offense(at, message);
    }
}
