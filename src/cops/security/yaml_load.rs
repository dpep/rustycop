//! Adapted from RuboCop's `security/yaml_load.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Security/YAMLLoad", |_config| Ok(YAMLLoad)).max_ruby(3, 0)
}

struct YAMLLoad;

impl Cop for YAMLLoad {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["load"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let is_yaml = |it: Node<'_>| it.is_global_const("YAML");
        let selector = node
            .selector()
            .filter(|_| node.receiver().is_some_and(is_yaml));
        if let Some(selector) = selector {
            let message = "Prefer using `YAML.safe_load` over `YAML.load`.";
            cx.offense_with_fix(selector, message, |fixer, _| {
                fixer.replace(selector, "safe_load")
            });
        }
    }
}
