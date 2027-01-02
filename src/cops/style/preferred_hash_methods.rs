//! Adapted from RuboCop's `style/preferred_hash_methods.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::plugin::{Cop, CopDef, Cx, Interests, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/PreferredHashMethods", |config| {
        let verbose = EnforcedStyle::new(config, &[("short", false), ("verbose", true)])?;
        Ok(PreferredHashMethods { verbose })
    })
}

struct PreferredHashMethods {
    verbose: EnforcedStyle<bool>,
}

impl Cop for PreferredHashMethods {
    fn interests(&self) -> Interests {
        Interests::new().calls(&["has_key?", "has_value?", "key?", "value?"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let (Some(method), Some(selector)) = (node.method_name(), node.selector()) else {
            return;
        };
        let is_verbose = method.starts_with("has_");
        if node.arguments().count() != 1 || is_verbose == self.verbose.chosen() {
            return;
        }
        let better = match method.strip_prefix("has_") {
            Some(short) => short.to_owned(),
            None => format!("has_{method}"),
        };
        let message = format!("Use `Hash#{better}` instead of `Hash#{method}`.");
        cx.offense_with_fix(selector, message, |fixer, _| {
            fixer.replace(selector, better)
        });
    }
}
