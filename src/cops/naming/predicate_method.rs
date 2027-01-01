//! Adapted from RuboCop's `naming/predicate_method.rb` (MIT, Copyright (c) Bozhidar
//! Batsov).

use crate::cops::support::allowed_methods::AllowedMethods;
use crate::cops::support::allowed_pattern::AllowedPatterns;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Value};

pub(crate) fn def() -> CopDef {
    CopDef::new("Naming/PredicateMethod", |config| {
        let mode = match config.get("Mode") {
            Some(Value::Str(mode) | Value::Symbol(mode)) => mode.as_str(),
            _ => "conservative",
        };
        let wayward = match config.get("WaywardPredicates") {
            Some(Value::Str(name)) => vec![name.clone()],
            Some(names) => names.strings().map(str::to_owned).collect(),
            None => Vec::new(),
        };
        Ok(PredicateMethod {
            is_conservative: mode == "conservative",
            allowed: AllowedMethods::new(config),
            allowed_patterns: AllowedPatterns::new(config)?,
            allows_bang: config.get("AllowBangMethods").is_some_and(Value::is_truthy),
            wayward,
        })
    })
}

struct PredicateMethod {
    is_conservative: bool,
    allowed: AllowedMethods,
    allowed_patterns: AllowedPatterns,
    allows_bang: bool,
    /// They end in `?` and return something else.
    wayward: Vec<String>,
}

impl Cop for PredicateMethod {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Def, Kind::Defs])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let (Some(name), Some(body)) = (node.method_name(), node.body()) else {
            return;
        };
        let is_unknown = |value: &Returned<'_>| match value {
            Returned::Node(node) if node.kind().is_call() => !self.is_boolean(value),
            Returned::Node(node) => matches!(node.kind(), Kind::Super | Kind::Zsuper),
            Returned::Literal => false,
        };
        // Most methods end with a call, and then the rest of them doesn't matter.
        let mut returned = Vec::new();
        add(last_value(Some(body)), &mut returned);
        if self.is_conservative && returned.iter().any(is_unknown) {
            return;
        }
        if self.is_allowed(node, name) {
            return;
        }
        for node in body.descendants().filter(|n| n.kind() == Kind::Return) {
            add(value_of(node), &mut returned);
        }
        if self.is_conservative && returned.iter().any(is_unknown) {
            return;
        }
        let message = if node.is_predicate_method() {
            if !self.may_return_other(&returned) {
                return;
            }
            "Non-predicate method names should not end with `?`."
        } else {
            if !self.returns_boolean(&returned) {
                return;
            }
            "Predicate method names should end with `?`."
        };
        cx.offense(node.loc(Part::Name).unwrap_or(node.span()), message);
    }
}

impl PredicateMethod {
    fn is_allowed(&self, node: Node<'_>, name: &str) -> bool {
        name == "initialize"
            || self.allowed.allow(name)
            || self.allowed_patterns.allow(name)
            || (self.allows_bang && node.is_bang_method())
            || node.is_operator_method()
    }

    /// `boolean_return?`
    fn is_boolean(&self, value: &Returned<'_>) -> bool {
        let Returned::Node(node) = value else {
            return false;
        };
        if matches!(node.kind(), Kind::True | Kind::False) {
            return true;
        }
        let name = node.method_name().filter(|_| node.kind().is_call());
        name.is_some_and(|name| {
            (node.is_predicate_method() || node.is_comparison_method() || node.is_negation_method())
                && !self.wayward.iter().any(|wayward| wayward == name)
        })
    }

    /// `all_return_values_boolean?`
    fn returns_boolean(&self, returned: &[Returned<'_>]) -> bool {
        let is_super = |value: &&Returned<'_>| matches!(value, Returned::Node(node) if matches!(node.kind(), Kind::Super | Kind::Zsuper));
        let mut values = returned.iter().filter(|value| !is_super(value)).peekable();
        values.peek().is_some() && values.all(|value| self.is_boolean(value))
    }

    /// `potential_non_predicate?`
    fn may_return_other(&self, returned: &[Returned<'_>]) -> bool {
        if self.is_conservative && returned.iter().any(|value| self.is_boolean(value)) {
            return false;
        }
        returned.iter().any(|value| match value {
            Returned::Literal => true,
            Returned::Node(node) => {
                node.is_literal() && !matches!(node.kind(), Kind::True | Kind::False)
            }
        })
    }
}

/// What a method may return.
#[derive(Clone, Copy)]
enum Returned<'a> {
    Node(Node<'a>),
    /// `nil` or an array, where the code doesn't say so.
    Literal,
}

/// `process_return_values`: the ends of each branch instead of the condition.
fn add<'a>(value: Returned<'a>, values: &mut Vec<Returned<'a>>) {
    let Returned::Node(node) = value else {
        values.push(value);
        return;
    };
    match node.kind() {
        Kind::While | Kind::Until => add(last_value(node.body()), values),
        kind if kind.is_conditional() => {
            for branch in node.branches() {
                add(last_value(branch), values);
            }
            if node.else_branch().is_none() {
                values.push(Returned::Literal);
            }
        }
        Kind::And | Kind::Or => {
            for side in [node.lhs(), node.rhs()].into_iter().flatten() {
                add(Returned::Node(side), values);
            }
        }
        _ => values.push(value),
    }
}

/// The value of a `return`'s argument, or of any other node.
fn value_of(node: Node<'_>) -> Returned<'_> {
    if node.kind() != Kind::Return {
        return Returned::Node(node);
    }
    let mut arguments = node.arguments();
    match (arguments.next(), arguments.next()) {
        (Some(one), None) => Returned::Node(one),
        _ => Returned::Literal,
    }
}

fn last_value(node: Option<Node<'_>>) -> Returned<'_> {
    let last = match node {
        Some(node) if node.kind() == Kind::Begin => node.children().last(),
        _ => node,
    };
    last.map_or(Returned::Literal, value_of)
}
