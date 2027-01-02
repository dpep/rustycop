//! Adapted from rubocop-performance's `performance/unfreeze_string.rb` (MIT, Copyright (c) 2012-26 Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

const MESSAGE: &str = "Use unary plus to get an unfrozen string literal.";

pub(crate) fn def() -> CopDef {
    CopDef::new("Performance/UnfreezeString", |config| {
        Ok(UnfreezeString {
            has_slow_dup: config.target_ruby() <= (3, 2),
        })
    })
    .min_ruby(2, 3)
}

struct UnfreezeString {
    has_slow_dup: bool,
}

impl Cop for UnfreezeString {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["dup", "new"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(receiver) = node.receiver() else {
            return;
        };
        let is_string = |it: Node<'_>| it.is_any(&[Kind::Str, Kind::Dstr]);
        let mut arguments = node.arguments();
        let argument = arguments.next();
        if arguments.next().is_some() {
            return;
        }
        let string = if node.is_method("dup") {
            if !self.has_slow_dup || argument.is_some() || !is_string(receiver) {
                return;
            }
            receiver.source()
        } else {
            let is_class = receiver.kind() == Kind::Const && receiver.source() == "String";
            if !is_class || !argument.is_none_or(is_string) {
                return;
            }
            argument.map_or("''", Node::source)
        };
        cx.offense_with_fix(node, MESSAGE, |fixer, _| {
            let is_in_call = node.parent().is_some_and(|it| it.kind() == Kind::Send);
            fixer.replace(
                node,
                match is_in_call {
                    true => format!("(+{string})"),
                    false => format!("+{string}"),
                },
            );
        });
    }
}
