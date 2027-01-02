//! Adapted from RuboCop's `style/redundant_min_max_by.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Literal, Node, Slot, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/RedundantMinMaxBy", |_| Ok(RedundantMinMaxBy))
}

struct RedundantMinMaxBy;

impl Cop for RedundantMinMaxBy {
    fn interests(&self) -> Interests {
        Interests::new().blocks_of(&["max_by", "min_by", "minmax_by"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(variable) = node.body().filter(|it| it.kind() == Kind::Lvar) else {
            return;
        };
        let (Some(block), Some(call)) = (returning(node, variable.name()), node.send_node()) else {
            return;
        };
        if call.has_arguments() {
            return;
        }
        let (Some(original), Some(selector)) = (call.method_name(), call.selector()) else {
            return;
        };
        let replacement = original.trim_end_matches("_by");
        let at = Span::new(selector.start, node.span().end);
        let message = format!("Use `{replacement}` instead of `{original} {block}`.");
        cx.offense_with_fix(at, message, |fixer, _| fixer.replace(at, replacement));
    }
}

/// The block as the message has it, if this is its only parameter.
fn returning(node: Node<'_>, name: Option<&str>) -> Option<String> {
    let name = name?;
    match node.kind() {
        Kind::Block => {
            let mut parameters = node.arguments();
            let first = parameters.next().filter(|it| it.kind() == Kind::Arg);
            let is_only = first?.name() == Some(name) && parameters.next().is_none();
            is_only.then(|| format!("{{ |{name}| {name} }}"))
        }
        Kind::Numblock => {
            let is_one = |slot| matches!(slot, Slot::Value(Literal::Int(1)));
            (name == "_1" && node.slots().any(is_one)).then(|| "{ _1 }".to_owned())
        }
        _ => (name == "it").then(|| "{ it }".to_owned()),
    }
}
