//! Adapted from rubocop-performance's `performance/times_map.rb` (MIT, Copyright (c) 2012-26 Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Performance/TimesMap", |_| Ok(TimesMap))
}

struct TimesMap;

impl Cop for TimesMap {
    fn interests(&self) -> Interests {
        Interests::new().calls(&["times"])
    }

    fn on_node<'a>(&self, times: Node<'a>, cx: &mut Cx<'a>) {
        let is_map = |it: &Node<'_>| {
            it.kind().is_call()
                && (it.is_method("map") || it.is_method("collect"))
                && it.receiver().is_some_and(|it| it.is(times))
        };
        let (Some(count), Some(map)) = (times.receiver(), times.parent().filter(is_map)) else {
            return;
        };
        let mut arguments = map.arguments();
        let node = match (arguments.next(), arguments.next()) {
            (None, _) => map.block_node(),
            (Some(pass), None) => (pass.kind() == Kind::BlockPass).then_some(map),
            _ => None,
        };
        let Some(node) = node.filter(|_| !times.has_arguments()) else {
            return;
        };
        if !count.is_any(&[Kind::Int, Kind::Float]) && !times.is_dot() {
            return;
        }
        let (number, name) = (count.source(), map.method_name().unwrap_or_default());
        let only_if = match count.kind().is_literal() {
            true => String::new(),
            false => format!(" only if `{number}` is always 0 or more"),
        };
        let message =
            format!("Use `Array.new({number})` with a block instead of `.times.{name}`{only_if}.");
        cx.offense_with_fix(node, message, |fixer, _| {
            let pass = map.first_argument();
            let pass = pass.map_or(String::new(), |it| format!(", {}", it.source()));
            fixer.replace(map, format!("Array.new({number}{pass})"));
        });
    }
}
