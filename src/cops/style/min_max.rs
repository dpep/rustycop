//! Adapted from RuboCop's `style/min_max.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/MinMax", |_config| Ok(MinMax))
}

struct MinMax;

impl Cop for MinMax {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Array, Kind::Return])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let mut items = node.children();
        let (Some(min), Some(max), None) = (items.next(), items.next(), items.next()) else {
            return;
        };
        let of = |call: Node<'a>, method| {
            let is_one =
                call.kind() == Kind::Send && call.is_method(method) && !call.has_arguments();
            call.receiver().filter(|_| is_one)
        };
        let (Some(receiver), Some(other)) = (of(min, "min"), of(max, "max")) else {
            return;
        };
        if !receiver.same_code(other) {
            return;
        }
        let at = match node.kind() {
            Kind::Return => min.span().to(max.span()),
            _ => node.span(),
        };
        let better = format!("{}.minmax", receiver.source());
        let message = format!("Use `{better}` instead of `{}`.", cx.text(at));
        cx.offense_with_fix(at, message, |fixer, _| fixer.replace(at, better));
    }
}
