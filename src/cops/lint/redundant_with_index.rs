use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Literal, Node, Part, Slot, Span};

const METHODS: [&str; 2] = ["each_with_index", "with_index"];

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/RedundantWithIndex", |_config| Ok(RedundantWithIndex))
}

struct RedundantWithIndex;

impl Cop for RedundantWithIndex {
    fn interests(&self) -> Interests {
        Interests::new().blocks_of(&METHODS)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(call) = node.send_node().filter(|call| call.kind().is_call()) else {
            return;
        };
        let (Some(receiver), Some(selector)) = (call.receiver(), call.selector()) else {
            return;
        };
        let is_each = call.is_method("each_with_index");
        // `a.with_index { }` has no `each` that could do without it.
        if !is_each && receiver.receiver().is_none() || takes_index(node) {
            return;
        }
        let at = Span::new(selector.start, call.span().end);
        let message = if is_each {
            "Use `each` instead of `each_with_index`."
        } else {
            "Remove redundant `with_index`."
        };
        cx.offense_with_fix(at, message, |fixer, _| {
            if is_each {
                fixer.replace(selector, "each");
            } else {
                fixer.remove(at);
                if let Some(dot) = call.loc(Part::Dot) {
                    fixer.remove(dot);
                }
            }
        });
    }
}

fn takes_index(block: Node<'_>) -> bool {
    match block.kind() {
        Kind::Block => {
            let mut parameters = block.arguments();
            let first = parameters.next();
            first.is_some_and(|first| first.kind() != Kind::Arg) || parameters.next().is_some()
        }
        Kind::Numblock => {
            let is_one = |slot| matches!(slot, Slot::Value(Literal::Int(1)));
            !block.slots().any(is_one)
        }
        _ => false,
    }
}
