use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/EmptyBlockParameter", |_config| {
        Ok(EmptyBlockParameter)
    })
}

struct EmptyBlockParameter;

impl Cop for EmptyBlockParameter {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Block])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(pipes) = node.args().filter(|args| args.has_span()) else {
            return;
        };
        if pipes.first_child().is_some() || node.send_node().is_some_and(Node::is_lambda_literal) {
            return;
        }
        cx.offense_with_fix(
            pipes,
            "Omit pipes for the empty block parameters.",
            |fixer, _| {
                if let Some(begin) = node.loc(Part::Begin) {
                    fixer.remove(Span::new(begin.end, pipes.span().end));
                }
            },
        );
    }
}
