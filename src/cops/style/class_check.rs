//! Adapted from RuboCop's `style/class_check.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::plugin::{Cop, CopDef, Cx, Interests, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/ClassCheck", |config| {
        let styles = [
            ("is_a?", ("is_a?", "kind_of?")),
            ("kind_of?", ("kind_of?", "is_a?")),
        ];
        let (good, bad) = EnforcedStyle::new(config, &styles)?.chosen();
        Ok(ClassCheck { good, bad })
    })
}

struct ClassCheck {
    good: &'static str,
    bad: &'static str,
}

impl Cop for ClassCheck {
    fn interests(&self) -> Interests {
        Interests::new().calls(&[self.bad])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(selector) = node.selector() else {
            return;
        };
        let (good, bad) = (self.good, self.bad);
        let message = format!("Prefer `Object#{good}` over `Object#{bad}`.");
        cx.offense_with_fix(selector, message, |fixer, _| {
            fixer.replace(selector, good);
        });
    }
}
