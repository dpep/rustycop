//! Adapted from RuboCop's `lint/big_decimal_new.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/BigDecimalNew", |_config| Ok(BigDecimalNew))
}

struct BigDecimalNew;

impl Cop for BigDecimalNew {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["new"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(constant) = node
            .receiver()
            .filter(|it| it.is_global_const("BigDecimal"))
        else {
            return;
        };
        let (Some(selector), Some(dot)) = (node.selector(), node.loc(Part::Dot)) else {
            return;
        };
        let message = "`BigDecimal.new()` is deprecated. Use `BigDecimal()` instead.";
        cx.offense_with_fix(selector, message, |fixer, _| {
            fixer.remove(selector);
            fixer.remove(dot);
            if let Some(cbase) = constant.namespace() {
                fixer.remove(cbase);
            }
        });
    }
}
