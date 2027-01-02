//! Adapted from RuboCop's `security/json_load.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Security/JSONLoad", |_config| Ok(JSONLoad))
}

struct JSONLoad;

impl Cop for JSONLoad {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["load", "restore"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let (Some(method), Some(selector)) = (node.method_name(), node.selector()) else {
            return;
        };
        let is_json = node.receiver().is_some_and(|it| it.is_global_const("JSON"));
        let Some(last) = node.last_argument().filter(|_| is_json) else {
            return;
        };
        let has_proc_options = node.arguments().count() == 2 && last.kind() == Kind::Hash;
        let is_choice = |it: Node<'_>| {
            it.key().is_some_and(|key| {
                key.kind() == Kind::Sym && key.name() == Some("create_additions")
            })
        };
        if !has_proc_options && last.each_node().any(is_choice) {
            return;
        }
        let message = format!("Prefer `JSON.parse` over `JSON.{method}`.");
        cx.offense_with_fix(selector, message, |fixer, _| {
            fixer.replace(selector, "parse")
        });
    }
}
