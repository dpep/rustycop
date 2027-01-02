//! Adapted from RuboCop's `lint/safe_navigation_with_empty.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/SafeNavigationWithEmpty", |_config| {
        Ok(SafeNavigationWithEmpty)
    })
}

struct SafeNavigationWithEmpty;

impl Cop for SafeNavigationWithEmpty {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::If])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let condition = node
            .condition()
            .filter(|it| it.kind() == Kind::Csend && it.is_method("empty?") && !it.has_arguments());
        let Some(condition) = condition else {
            return;
        };
        let Some(receiver) = condition.receiver().filter(|it| it.kind() != Kind::Csend) else {
            return;
        };
        let message = "Avoid calling `empty?` with the safe navigation operator in conditionals.";
        cx.offense_with_fix(condition, message, |fixer, _| {
            let receiver = receiver.source();
            fixer.replace(condition, format!("{receiver} && {receiver}.empty?"));
        });
    }
}
