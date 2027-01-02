//! Adapted from RuboCop's `style/invertible_unless_condition.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::util::only;
use crate::plugin::{Cop, CopConfig, CopDef, Cx, Fixer, Interests, Kind, Node, Part, Value};
use std::collections::HashMap;

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/InvertibleUnlessCondition", |config| {
        let methods = inverse_methods(config);
        Ok(InvertibleUnlessCondition { methods })
    })
}

struct InvertibleUnlessCondition {
    methods: HashMap<String, String>,
}

impl Cop for InvertibleUnlessCondition {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::If])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(condition) = node.condition().filter(|_| node.is_unless()) else {
            return;
        };
        if !self.is_invertible(condition, cx) {
            return;
        }
        let (prefer, current) = (self.inverted(condition), condition.source());
        let message = format!("Prefer `if {prefer}` over `unless {current}`.");
        cx.offense_with_fix(node, message, |fixer, _| {
            if let Some(keyword) = node.loc(Part::Keyword) {
                fixer.replace(keyword, "if");
            }
            self.correct(fixer, condition);
        });
    }
}

/// The methods by the names of their opposites. In the config they are symbols.
fn inverse_methods(config: &CopConfig) -> HashMap<String, String> {
    let methods = config.get("InverseMethods").and_then(Value::as_map);
    let pairs = methods.into_iter().flat_map(|methods| methods.iter());
    let symbols = pairs.filter_map(|(name, inverse)| {
        Some((name.strip_prefix(':')?.to_owned(), inverse.to_string()))
    });
    symbols.collect()
}

impl InvertibleUnlessCondition {
    fn is_invertible<'a>(&self, condition: Node<'a>, cx: &mut Cx<'a>) -> bool {
        match condition.kind() {
            Kind::Begin => {
                only(condition.children()).is_some_and(|inside| self.is_invertible(inside, cx))
            }
            Kind::Send if condition.is_method("<") => match condition.first_argument() {
                Some(other) => !is_class(other) && self.methods.contains_key("<"),
                None => {
                    cx.hand_over("`<` without an argument");
                    false
                }
            },
            Kind::Send => condition
                .method_name()
                .is_some_and(|name| name == "!" || self.methods.contains_key(name)),
            Kind::And | Kind::Or => {
                let mut sides = condition.children();
                sides.all(|side| self.is_invertible(side, cx))
            }
            _ => false,
        }
    }

    fn inverse(&self, call: Node<'_>) -> &str {
        let inverse = call.method_name().and_then(|name| self.methods.get(name));
        inverse.map_or("", String::as_str)
    }

    /// `preferred_condition`
    fn inverted(&self, condition: Node<'_>) -> String {
        match condition.kind() {
            Kind::Begin => {
                let inside = condition.first_child().map(|it| self.inverted(it));
                format!("({})", inside.unwrap_or_default())
            }
            Kind::And | Kind::Or => {
                let side = |side: Node<'_>| match needs_parentheses(condition, side) {
                    true => format!("({})", self.inverted(side)),
                    false => self.inverted(side),
                };
                let sides: Vec<String> = condition.children().map(side).collect();
                sides.join(&format!(" {} ", inverse_operator(condition)))
            }
            _ => self.inverted_call(condition),
        }
    }

    fn inverted_call(&self, call: Node<'_>) -> String {
        let receiver = call.receiver().map(Node::source);
        if call.is_method("!") {
            return receiver.unwrap_or_default().to_owned();
        }
        let inverse = self.inverse(call);
        let dotted = receiver.map_or(String::new(), |it| format!("{it}."));
        let arguments: Vec<&str> = call.arguments().map(Node::source).collect();
        let arguments = arguments.join(", ");
        if !call.has_arguments() {
            format!("{dotted}{inverse}")
        } else if call.is_operator_method() {
            format!("{} {inverse} {arguments}", receiver.unwrap_or_default())
        } else if call.is_parenthesized() {
            format!("{dotted}{inverse}({arguments})")
        } else {
            format!("{dotted}{inverse} {arguments}")
        }
    }

    fn correct(&self, fixer: &mut Fixer, condition: Node<'_>) {
        match condition.kind() {
            Kind::Begin => {
                if let Some(inside) = condition.first_child() {
                    self.correct(fixer, inside);
                }
            }
            Kind::And | Kind::Or => {
                if let Some(operator) = condition.loc(Part::Operator) {
                    fixer.replace(operator, inverse_operator(condition));
                }
                for side in condition.children() {
                    self.correct(fixer, side);
                    if needs_parentheses(condition, side) {
                        fixer.wrap(side, "(", ")");
                    }
                }
            }
            _ => {
                if let Some(name) = condition.selector() {
                    match condition.is_method("!") {
                        true => fixer.remove(name),
                        false => fixer.replace(name, self.inverse(condition)),
                    }
                }
            }
        }
    }
}

/// `inheritance_check?`: `a < Foo` asks about classes, and has no opposite.
fn is_class(node: Node<'_>) -> bool {
    let name = node.name().filter(|_| node.kind() == Kind::Const);
    name.is_some_and(|name| name.to_uppercase() != name)
}

fn inverse_operator(condition: Node<'_>) -> &'static str {
    match condition.operator() {
        Some("&&") => "||",
        Some("||") => "&&",
        Some("and") => "or",
        _ => "and",
    }
}

/// An `&&` in an `||` becomes an `||` in an `&&`.
fn needs_parentheses(condition: Node<'_>, side: Node<'_>) -> bool {
    condition.kind() == Kind::Or && side.kind() == Kind::And
}
