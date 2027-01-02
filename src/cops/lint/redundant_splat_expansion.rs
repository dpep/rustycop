//! Adapted from RuboCop's `lint/redundant_splat_expansion.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/RedundantSplatExpansion", |config| {
        let option = config.get("AllowPercentLiteralArrayArgument");
        Ok(RedundantSplatExpansion {
            allows_percent: option.is_none_or(|it| it.is_truthy()),
        })
    })
}

struct RedundantSplatExpansion {
    allows_percent: bool,
}

impl Cop for RedundantSplatExpansion {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Splat])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let (Some(value), Some(parent)) = (node.first_child(), node.parent()) else {
            return;
        };
        let is_argument = parent.kind().is_call();
        let is_array = parent.kind() == Kind::Array;
        let is_element =
            is_array && parent.loc(Part::Begin).is_some() && parent.loc(Part::End).is_some();
        let is_new = is_array_new(value);
        match value.kind() {
            Kind::Str | Kind::Dstr | Kind::Int | Kind::Float => {}
            Kind::Array if !value.children().is_empty() => {}
            _ if is_new && is_array && is_alone(value, parent) => {}
            _ => return,
        }
        let message = match value.kind() {
            Kind::Array if is_argument || is_element => {
                if self.allows_percent && is_argument && value.is_percent_literal() {
                    return;
                }
                "Pass array contents as separate arguments."
            }
            _ => "Replace splat expansion with comma separated values.",
        };
        cx.offense_with_fix(node, message, |fixer, cx| {
            let is_exception = || {
                let around = parent.parent();
                around.is_some_and(|it| it.kind() == Kind::Resbody)
            };
            if is_new {
                fixer.replace(parent, value.source());
            } else if value.kind() != Kind::Array {
                match is_array && !parent.is_bracketed() {
                    true => fixer.replace(node, format!("[{}]", value.source())),
                    false => fixer.replace(node, value.source()),
                }
            } else if parent.kind() == Kind::When || is_argument || is_element || is_exception() {
                fixer.replace(node, elements(value, cx));
            } else if let Some(star) = node.loc(Part::Operator) {
                fixer.replace(star, "");
            }
        });
    }
}

/// `Array.new`, with or without a block.
fn is_array_new(node: Node<'_>) -> bool {
    let call = match node.kind() {
        Kind::Block => node.send_node().unwrap_or(node),
        _ => node,
    };
    call.kind() == Kind::Send
        && call.is_method("new")
        && call
            .receiver()
            .is_some_and(|it| it.is_global_const("Array"))
}

/// Nothing but the `Array.new` is in an array, which is a statement or assigned to one variable.
fn is_alone(value: Node<'_>, array: Node<'_>) -> bool {
    use Kind::*;
    let has_others = value.kind() == Send && array.children().count() > 1;
    let is_assigned = |it: Node<'_>| it.is_any(&[Lvasgn, Ivasgn, Cvasgn, Gvasgn, Casgn]);
    !has_others && array.parent().is_none_or(is_assigned)
}

/// `remove_brackets`
fn elements(array: Node<'_>, cx: &Cx<'_>) -> String {
    let elements: Vec<&str> = array.children().map(Node::source).collect();
    let begin = array.loc(Part::Begin).map_or("", |begin| cx.text(begin));
    let (before, after) = match begin.get(..2) {
        Some("%w") => ("'", "'"),
        Some("%W") => ("\"", "\""),
        Some("%i") => (":", ""),
        Some("%I") => (":\"", "\""),
        _ => ("", ""),
    };
    let between = format!("{after}, {before}");
    format!("{before}{}{after}", elements.join(&between))
}
