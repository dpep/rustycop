//! Adapted from RuboCop's `style/map_join.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::util::only_parameter;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Literal, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/MapJoin", |_| Ok(MapJoin))
}

struct MapJoin;

impl Cop for MapJoin {
    fn interests(&self) -> Interests {
        Interests::new().calls(&["join"])
    }

    fn on_node<'a>(&self, join: Node<'a>, cx: &mut Cx<'a>) {
        let Some(map) = join.receiver().filter(|it| converts_to_strings(*it)) else {
            return;
        };
        let call = map.send_node().unwrap_or(map);
        let Some(name) = call.selector() else {
            return;
        };
        let message = format!(
            "Remove redundant `{}(&:to_s)` before `join`.",
            cx.text(name)
        );
        cx.offense_with_fix(name, message, |fixer, cx| {
            let Some(receiver) = call.receiver() else {
                let rest = join.loc(Part::Dot);
                fixer.remove(rest.map_or(map.span(), |dot| map.span().to(dot)));
                return;
            };
            let Some(dot) = call.loc(Part::Dot) else {
                return;
            };
            let mut redundant = dot.to(map.span());
            if receiver.last_line() < cx.line(dot.start) {
                redundant.start = receiver.span().end;
            }
            fixer.remove(redundant);
        });
    }
}

/// `a.map(&:to_s)` or `a.map { |b| b.to_s }`
fn converts_to_strings(map: Node<'_>) -> bool {
    let call = map.send_node().unwrap_or(map);
    if !call.kind().is_call() || !(call.is_method("map") || call.is_method("collect")) {
        return false;
    }
    let mut arguments = call.arguments();
    let argument = arguments.next();
    if !map.kind().is_any_block() {
        let method = argument.filter(|it| it.kind() == Kind::BlockPass);
        let method = method.and_then(Node::first_child);
        let is_to_s =
            |it: Node<'_>| it.kind() == Kind::Sym && it.value() == Some(Literal::Str("to_s"));
        return method.is_some_and(is_to_s) && arguments.is_empty();
    }
    let body = map.body().filter(|it| it.kind() == Kind::Send);
    let receiver = body
        .filter(|it| it.is_method("to_s") && !it.has_arguments())
        .and_then(Node::receiver);
    let variable = receiver.filter(|it| it.kind() == Kind::Lvar);
    argument.is_none()
        && variable.is_some_and(|it| it.name().is_some() && it.name() == only_parameter(map))
}
