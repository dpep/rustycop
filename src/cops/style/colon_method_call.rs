use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/ColonMethodCall", |_config| Ok(ColonMethodCall))
}

struct ColonMethodCall;

impl Cop for ColonMethodCall {
    fn interests(&self) -> Interests {
        Interests::new()
    }

    /// Nearly every `::` is a constant's, so the text rules out most files before any
    /// call is looked at.
    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        let text = cx.source().text().as_bytes();
        let may_call = |at: usize| {
            text.get(at + 2)
                .is_some_and(|next| !next.is_ascii_uppercase())
        };
        if !memchr::memmem::find_iter(text, "::").any(may_call) {
            return;
        }
        for call in cx.root().into_iter().flat_map(Node::each_node) {
            if call.kind() == Kind::Send {
                check(call, cx);
            }
        }
    }
}

fn check<'a>(call: Node<'a>, cx: &mut Cx<'a>) {
    let (Some(receiver), Some(dot)) = (call.receiver(), call.loc(Part::Dot)) else {
        return;
    };
    if cx.text(dot) != "::" || call.is_camel_case_method() || is_java_interop(receiver) {
        return;
    }
    cx.offense_with_fix(dot, "Do not use `::` for method calls.", |fixer, _| {
        fixer.replace(dot, ".");
    });
}

/// `Java::int`, where JRuby wants the `::`.
fn is_java_interop(receiver: Node<'_>) -> bool {
    let first = std::iter::successors(Some(receiver), |node| node.receiver()).last();
    first.is_some_and(|first| {
        first.kind() == Kind::Const && first.name() == Some("Java") && first.namespace().is_none()
    })
}
