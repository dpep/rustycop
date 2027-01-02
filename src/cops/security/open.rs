//! Adapted from RuboCop's `security/open.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Literal, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Security/Open", |_config| Ok(Open))
}

struct Open;

impl Cop for Open {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["open"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let receiver = match node.receiver() {
            None => "Kernel#".to_owned(),
            Some(uri) if uri.is_global_const("URI") => format!("{}.", uri.source()),
            Some(_) => return,
        };
        let code = node.first_argument().filter(|code| !is_safe(*code));
        if let (Some(_), Some(selector)) = (code, node.selector()) {
            let message = format!("The use of `{receiver}open` is a serious security risk.");
            cx.offense(selector, message);
        }
    }
}

/// It starts with text that is no `|`.
fn is_safe(code: Node<'_>) -> bool {
    match code.kind() {
        Kind::Str => match code.value() {
            Some(Literal::Str(text)) => !text.is_empty() && !text.starts_with('|'),
            Some(Literal::Bytes(text)) => !text.starts_with(b"|"),
            _ => false,
        },
        Kind::Dstr => code.first_child().is_some_and(is_safe),
        Kind::Send if code.is_method("+") => code
            .receiver()
            .is_some_and(|it| it.kind() == Kind::Str && is_safe(it)),
        _ => false,
    }
}
