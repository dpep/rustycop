//! Adapted from RuboCop's `style/redundant_argument.rb` (MIT, Copyright (c) Bozhidar
//! Batsov).

use crate::cops::support::range_help::{Space, with_surrounding_space};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Literal, Node, Part, Value};
use std::collections::HashMap;

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/RedundantArgument", |config| {
        let methods = config.get("Methods").and_then(Value::as_map);
        let methods = methods.into_iter().flat_map(|methods| methods.iter());
        Ok(RedundantArgument {
            defaults: methods
                .map(|(name, default)| (name.to_owned(), default.inspect()))
                .collect(),
        })
    })
}

struct RedundantArgument {
    /// By method, as Ruby inspects it.
    defaults: HashMap<String, String>,
}

impl Cop for RedundantArgument {
    fn interests(&self) -> Interests {
        let names: Vec<&String> = self.defaults.keys().collect();
        Interests::new().calls(&names)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let mut arguments = node.arguments();
        let (Some(argument), None) = (arguments.next(), arguments.next()) else {
            return;
        };
        let Some(method) = node.method_name() else {
            return;
        };
        if (node.receiver().is_none() && !matches!(method, "exit" | "exit!"))
            || self.defaults.get(method) != inspected(argument).as_ref()
        {
            return;
        }
        let parentheses = node.loc(Part::Begin).zip(node.loc(Part::End));
        let at = match parentheses.filter(|_| node.is_parenthesized()) {
            Some((begin, end)) => begin.to(end),
            None => {
                let space = Space {
                    newlines: false,
                    ..Space::default()
                };
                with_surrounding_space(cx, argument, space)
            }
        };
        let message = format!(
            "Argument {} is redundant because it is implied by default.",
            argument.source()
        );
        cx.offense_with_fix(at, message, |fixer, _| fixer.remove(at));
    }
}

/// A literal as Ruby would print it, and other code as it is.
fn inspected(node: Node<'_>) -> Option<String> {
    let value = match node.kind() {
        Kind::Dstr => Value::Str(text_of(node)?),
        kind => match (kind, node.value()) {
            (_, None) => return Some(node.source().to_owned()),
            (Kind::Sym, Some(Literal::Str(name))) => Value::Symbol(name.to_owned()),
            (_, Some(Literal::Str(text))) => Value::Str(text.to_owned()),
            (_, Some(Literal::Int(value))) => Value::Int(value),
            (_, Some(Literal::Float(value))) => Value::Float(value),
            _ => return None,
        },
    };
    Some(value.inspect())
}

/// `"a" "b"` joined, with interpolations as they are written.
fn text_of(node: Node<'_>) -> Option<String> {
    let part = |part: Node<'_>| match part.kind() {
        Kind::Str => part.str_value().map(str::to_owned),
        Kind::Dstr => text_of(part),
        _ => Some(part.source().to_owned()),
    };
    node.children().map(part).collect()
}
