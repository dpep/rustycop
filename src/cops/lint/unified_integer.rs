//! Adapted from RuboCop's `lint/unified_integer.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Node, Part};

const OLD: [&str; 2] = ["Fixnum", "Bignum"];

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/UnifiedInteger", |config| {
        let has_integer = config.target_ruby() > (2, 3);
        Ok(UnifiedInteger { has_integer })
    })
}

struct UnifiedInteger {
    /// For all integers.
    has_integer: bool,
}

impl Cop for UnifiedInteger {
    fn interests(&self) -> Interests {
        Interests::new().consts(&OLD)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(class) = OLD.into_iter().find(|class| node.is_global_const(class)) else {
            return;
        };
        let message = format!("Use `Integer` instead of `{class}`.");
        cx.offense_with_fix(node, message, |fixer, _| {
            if let Some(name) = node.loc(Part::Name).filter(|_| self.has_integer) {
                fixer.replace(name, "Integer");
            }
        });
    }
}
