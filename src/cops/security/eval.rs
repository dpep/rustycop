//! Adapted from RuboCop's `security/eval.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::recursive_literal::is_literal_throughout;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Security/Eval", |_config| Ok(Eval))
}

struct Eval;

impl Cop for Eval {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["eval"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let is_kernel = node.receiver().is_none_or(|receiver| {
            receiver.is_command("binding") && !receiver.has_arguments()
                || receiver.is_global_const("Kernel")
        });
        let code = node.first_argument().filter(|code| match code.kind() {
            Kind::Str => false,
            Kind::Dstr => !is_literal_throughout(*code, Kind::is_literal),
            _ => true,
        });
        if let (true, Some(_), Some(selector)) = (is_kernel, code, node.selector()) {
            cx.offense(selector, "The use of `eval` is a serious security risk.");
        }
    }
}
