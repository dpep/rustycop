//! Adapted from RuboCop's `bundler/duplicated_group.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::range_help::columns_on_first_line;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};
use std::collections::HashMap;

pub(crate) fn def() -> CopDef {
    CopDef::new("Bundler/DuplicatedGroup", |_config| Ok(DuplicatedGroup))
}

struct DuplicatedGroup;

impl Cop for DuplicatedGroup {
    fn interests(&self) -> Interests {
        Interests::new()
    }

    fn on_start(&self, cx: &mut Cx<'_>) {
        let Some(root) = cx.root() else {
            return;
        };
        let mut lines: HashMap<String, u32> = HashMap::new();
        for group in root.each_node().filter(|it| it.is_command("group")) {
            let Some(attributes) = attributes(group) else {
                cx.hand_over("a group's name is no symbol or string");
                return;
            };
            let key = source_key(group) + &attributes;
            let Some(line) = lines.get(&key) else {
                lines.insert(key, group.first_line());
                continue;
            };
            let names: Vec<&str> = group.arguments().map(Node::source).collect();
            let message = format!(
                "Gem group `{}` already defined on line {line} of the Gemfile.",
                names.join(", ")
            );
            cx.offense(columns_on_first_line(cx, group), message);
        }
    }
}

/// The `source`, `git`, `platforms` or `path` block around it.
fn source_key(group: Node<'_>) -> String {
    let is_source = |it: &Node<'_>| {
        let names = ["source", "git", "platforms", "path"];
        it.kind() == Kind::Block && it.method_name().is_some_and(|name| names.contains(&name))
    };
    let Some(call) = group.ancestors().find(is_source).and_then(Node::send_node) else {
        return String::new();
    };
    let argument = call.first_argument().map_or("", Node::source);
    call.method_name().unwrap_or_default().to_owned() + argument
}

/// The arguments in order, or `None` if one is written in a way that the cop would compare by
/// its value.
fn attributes(group: Node<'_>) -> Option<String> {
    use Kind::*;
    let mut all = Vec::new();
    for argument in group.arguments() {
        all.push(match argument.kind() {
            Hash => {
                let mut pairs: Vec<&str> = argument.pairs().map(Node::source).collect();
                pairs.sort_unstable();
                pairs.join(", ")
            }
            Str => argument.str_value()?.to_owned(),
            Sym => argument.name()?.to_owned(),
            Int | Float | Rational | Complex | Dstr | Xstr => return None,
            _ => argument.source().to_owned(),
        });
    }
    all.sort_unstable();
    Some(all.concat())
}
