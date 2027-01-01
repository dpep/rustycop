use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/NextWithoutAccumulator", |_config| {
        Ok(NextWithoutAccumulator)
    })
}

struct NextWithoutAccumulator;

impl Cop for NextWithoutAccumulator {
    fn interests(&self) -> Interests {
        Interests::new().blocks_of(&["reduce", "inject"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(call) = node.send_node().filter(|call| call.kind().is_call()) else {
            return;
        };
        let mut arguments = call.arguments();
        let starts_with_value = arguments.next().is_some_and(|arg| arg.kind() != Kind::Sym);
        if !starts_with_value || arguments.next().is_some() {
            return;
        }
        let Some(body) = node.body().filter(|body| body.kind() == Kind::Begin) else {
            return;
        };
        let is_void = |next: &Node<'a>| {
            let block = || next.ancestors().find(|a| a.kind().is_any_block());
            next.kind() == Kind::Next
                && next.first_child().is_none()
                && block().is_some_and(|block| block.is(node))
        };
        if let Some(next) = body.each_node().find(is_void) {
            cx.offense(
                next,
                "Use `next` with an accumulator argument in a `reduce`.",
            );
        }
    }
}
