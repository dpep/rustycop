//! Adapted from RuboCop's `lint/redundant_string_coercion.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/RedundantStringCoercion", |_config| {
        Ok(RedundantStringCoercion)
    })
}

struct RedundantStringCoercion;

impl Cop for RedundantStringCoercion {
    fn interests(&self) -> Interests {
        Interests::new()
            .kinds(&[Kind::Dstr, Kind::Xstr, Kind::Dsym, Kind::Regexp])
            .sends(&["print", "puts", "warn"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let is_coercion =
            |it: &Node<'_>| it.kind().is_call() && it.is_method("to_s") && !it.has_arguments();
        if node.kind() == Kind::Send {
            let method = node.method_name().unwrap_or_default();
            if node.receiver().is_none() {
                for call in node.arguments().filter(is_coercion) {
                    report(call, &format!("`{method}`"), cx);
                }
            }
            return;
        }
        for part in node.children().filter(|part| part.kind() == Kind::Begin) {
            if let Some(call) = part.children().last().filter(is_coercion) {
                report(call, "interpolation", cx);
            }
        }
    }
}

fn report<'a>(call: Node<'a>, context: &str, cx: &mut Cx<'a>) {
    let Some(selector) = call.selector() else {
        return;
    };
    let Some(receiver) = call.receiver() else {
        let message = format!("Use `self` instead of `Object#to_s` in {context}.");
        cx.offense_with_fix(selector, message, |fixer, _| fixer.replace(call, "self"));
        return;
    };
    let message = format!("Redundant use of `Object#to_s` in {context}.");
    cx.offense_with_fix(selector, message, |fixer, _| {
        let end = receiver.span().end;
        let is_before_body = receiver
            .each_node()
            .any(|it| it.loc(Part::HeredocEnd).is_some_and(|at| at.end > end));
        let dot = call.loc(Part::Dot).filter(|_| is_before_body);
        let start = dot.map_or(end, |dot| dot.start);
        fixer.remove(Span::new(start, call.span().end));
    });
}
