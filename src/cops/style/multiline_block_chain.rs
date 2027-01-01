use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/MultilineBlockChain", |_config| {
        Ok(MultilineBlockChain)
    })
}

struct MultilineBlockChain;

impl Cop for MultilineBlockChain {
    fn interests(&self) -> Interests {
        Interests::new().kinds(Kind::ANY_BLOCK).multiline()
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(call) = node.send_node() else {
            return;
        };
        let end = call.each_node().find_map(end_of_multiline_receiver);
        if let Some(end) = end {
            let chain = Span::new(end.start, call.span().end);
            cx.offense(chain, "Avoid multi-line chains of blocks.");
        }
    }
}

/// The `end` or `}` in `a { }.b`, when the block is on several lines.
fn end_of_multiline_receiver(call: Node<'_>) -> Option<Span> {
    let receiver = call.receiver().filter(|_| call.kind().is_call())?;
    if !receiver.kind().is_any_block() || receiver.is_single_line() {
        return None;
    }
    receiver.loc(Part::End)
}
