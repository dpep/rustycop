//! Adapted from RuboCop's `style/inverse_methods.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::ignored_node::{ignore_node, is_part_of_ignored_node};
use crate::plugin::{ConfigError, CopConfig};
use crate::plugin::{Cop, CopDef, Cx, Fixer, Interests, Kind, Node, Part, RubyRegex, Span, Value};
use std::collections::HashMap;

const COMPARISONS: [&str; 4] = ["<=", ">=", "<", ">"];
const EQUALITY: [&str; 8] = ["==", "!=", "=~", "!~", "<=", ">=", "<", ">"];

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/InverseMethods", |config| {
        Ok(InverseMethods {
            methods: both_ways(config, "InverseMethods"),
            blocks: both_ways(config, "InverseBlocks"),
            camel_case: RubyRegex::new("[A-Z]+[a-z]+").map_err(ConfigError)?,
        })
    })
}

struct InverseMethods {
    methods: HashMap<String, String>,
    blocks: HashMap<String, String>,
    camel_case: RubyRegex,
}

/// A setting with symbols for keys and values, and the same the other way around.
fn both_ways(config: &CopConfig, option: &str) -> HashMap<String, String> {
    let pairs = config.get(option).and_then(Value::as_map);
    let pairs = pairs.into_iter().flat_map(|pairs| pairs.iter());
    let pairs = pairs.filter_map(|(key, value)| match value {
        Value::Symbol(value) => Some((key.strip_prefix(':')?.to_owned(), value.clone())),
        _ => None,
    });
    let pairs: Vec<(String, String)> = pairs.collect();
    let inverted = pairs
        .iter()
        .map(|(key, value)| (value.clone(), key.clone()));
    let inverted: Vec<(String, String)> = inverted.collect();
    pairs.into_iter().chain(inverted).collect()
}

impl Cop for InverseMethods {
    fn interests(&self) -> Interests {
        let blocks = [Kind::Block, Kind::Numblock, Kind::Itblock];
        Interests::new().sends(&["!"]).kinds(&blocks)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if node.kind() == Kind::Send {
            self.check_call(node, cx);
        } else {
            self.check_block(node, cx);
        }
    }
}

impl InverseMethods {
    fn check_call<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(on) = node.receiver().filter(|_| !node.has_arguments()) else {
            return;
        };
        let only_child = || {
            on.first_child()
                .filter(|child| child.right_sibling().is_none())
        };
        let call = match on.kind() {
            Kind::Begin => only_child(),
            kind if kind.is_any_block() => on.send_node().filter(|call| !call.has_arguments()),
            _ => Some(on),
        };
        let Some(call) = call.filter(|call| call.kind().is_call()) else {
            return;
        };
        let (Some(receiver), Some(method)) = (call.receiver(), call.method_name()) else {
            return;
        };
        let Some(inverse) = self.methods.get(method) else {
            return;
        };
        let is_comparison = COMPARISONS.contains(&method);
        let is_class =
            |node: Node<'_>| node.kind() == Kind::Const && self.camel_case.is_match(node.source());
        let mut arguments = call.arguments();
        let compared = arguments.next().filter(|_| arguments.next().is_none());
        if is_negated(node)
            || call.kind() == Kind::Csend && (is_comparison || matches!(method, "any?" | "none?"))
            || is_part_of_ignored_node(cx, node)
            || is_comparison && (is_class(receiver) || compared.is_some_and(is_class))
        {
            return;
        }
        cx.offense_with_fix(node, message(method, inverse), |fixer, _| {
            let Some(selector) = node.loc(Part::Selector) else {
                return;
            };
            if !keeps_parentheses(node, call) {
                fixer.remove(Span::new(selector.start, call.span().start));
                let in_parentheses = call.parent().is_some_and(|p| p.kind() == Kind::Begin);
                if EQUALITY.contains(&method) || in_parentheses {
                    fixer.remove(Span::new(call.span().end, node.span().end));
                }
            } else if node.is_parenthesized() {
                fixer.remove(selector);
            } else {
                fixer.remove(Span::new(selector.start, on.span().start));
            }
            if let Some(name) = call.loc(Part::Selector) {
                fixer.replace(name, inverse.as_str());
            }
        });
    }

    fn check_block<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let call = node.send_node().filter(|call| call.kind().is_call());
        let Some(call) = call.filter(|call| call.receiver().is_some() && !call.has_arguments())
        else {
            return;
        };
        let method = call.method_name().unwrap_or_default();
        let Some(inverse) = self.blocks.get(method) else {
            return;
        };
        let last = node.body().and_then(|body| match body.kind() {
            Kind::Begin => body.children().last(),
            _ => Some(body),
        });
        let Some(last) = last.filter(|last| is_negative(*last)) else {
            return;
        };
        if is_negated(node) && node.parent().is_some_and(is_negated)
            || node.descendants().any(|node| node.kind() == Kind::Next)
        {
            return;
        }
        ignore_node(cx, last);
        cx.offense_with_fix(node, message(method, inverse), |fixer, _| {
            if let Some(name) = call.loc(Part::Selector) {
                fixer.replace(name, inverse.as_str());
            }
            make_positive(last, fixer);
        });
    }
}

fn message(method: &str, inverse: &str) -> String {
    format!("Use `{inverse}` instead of inverting `{method}`.")
}

fn is_negated(node: Node<'_>) -> bool {
    node.parent().is_some_and(|parent| parent.is_method("!"))
}

/// `!a`, `a != b` or `a !~ b`, without a safe navigation for the last two.
fn is_negative(node: Node<'_>) -> bool {
    match node.method_name() {
        Some("!") => node.kind().is_call() && !node.has_arguments(),
        Some("!=" | "!~") => node.kind() == Kind::Send && node.receiver().is_some(),
        _ => false,
    }
}

fn make_positive(node: Node<'_>, fixer: &mut Fixer) {
    let Some(selector) = node.loc(Part::Selector) else {
        return;
    };
    match node.method_name() {
        Some("!=") => fixer.replace(selector, "=="),
        Some("!~") => fixer.replace(selector, "=~"),
        _ => {
            if let Some(dot) = node.loc(Part::Dot) {
                fixer.remove(Span::new(dot.start, node.span().end));
            }
            fixer.remove(selector);
        }
    }
}

/// `keep_parentheses?`: without them, the code around would take a part of the comparison.
fn keeps_parentheses(node: Node<'_>, call: Node<'_>) -> bool {
    let has_parentheses =
        node.is_parenthesized() || node.receiver().is_some_and(|on| on.kind() == Kind::Begin);
    let Some(parent) = node.parent().filter(|parent| parent.kind().is_call()) else {
        return false;
    };
    let is_operation = parent.is_operator_method()
        && parent.loc(Part::Dot).is_none()
        && !parent.is_method("[]")
        && !parent.is_method("[]=");
    has_parentheses
        && call.is_operator_method()
        && (is_operation || parent.receiver().is_some_and(|on| on.is(node)))
}
