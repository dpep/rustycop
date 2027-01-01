//! Adapted from RuboCop's `style/numeric_predicate.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::allowed_methods::AllowedMethods;
use crate::cops::support::allowed_pattern::AllowedPatterns;
use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::ignored_node::{ignore_node, is_ignored_node};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Literal, Node};

const PREDICATES: [(&str, &str); 3] = [("zero?", "=="), ("positive?", ">"), ("negative?", "<")];

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/NumericPredicate", |config| {
        let styles = [("predicate", true), ("comparison", false)];
        Ok(NumericPredicate {
            wants_predicate: EnforcedStyle::new(config, &styles)?.chosen(),
            has_bitwise_cop: config.is_enabled("Style/BitwisePredicate")
                && config.target_ruby() >= (2, 5),
            is_modern: config.target_ruby() >= (2, 3),
            methods: AllowedMethods::new(config),
            patterns: AllowedPatterns::new(config)?,
        })
    })
}

struct NumericPredicate {
    wants_predicate: bool,
    has_bitwise_cop: bool,
    /// Ruby has `positive?` and `negative?`.
    is_modern: bool,
    methods: AllowedMethods,
    patterns: AllowedPatterns,
}

impl Cop for NumericPredicate {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["==", ">", "<", "positive?", "negative?", "zero?"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some((number, operator)) = self.check(node) else {
            return;
        };
        if !self.is_modern && operator != "==" && operator != "zero?" {
            return;
        }
        let around = node
            .ancestors()
            .filter(|around| around.kind() == Kind::Send || around.kind().is_any_block());
        if self.has_bitwise_cop && is_bitwise(node)
            || self.allows(node)
            || around.into_iter().any(|around| self.allows(around))
        {
            return;
        }
        let preferred = self.preferred(node, number, operator);
        let message = format!("Use `{preferred}` instead of `{}`.", node.source());
        cx.offense_with_fix(node, message, |fixer, cx| {
            let mut around = node.ancestors().filter(|node| node.kind() == Kind::Send);
            if !around.any(|around| is_ignored_node(cx, around)) {
                fixer.replace(node, preferred);
                ignore_node(cx, node);
            }
        });
    }
}

impl NumericPredicate {
    fn allows(&self, node: Node<'_>) -> bool {
        let name = node.method_name().unwrap_or_default();
        self.methods.allow(name) || self.patterns.allow(name)
    }

    /// The number, and the predicate or the operator with the number on its left.
    fn check<'a>(&self, node: Node<'a>) -> Option<(Node<'a>, &'a str)> {
        let (name, number) = (node.method_name()?, node.receiver()?);
        let mut arguments = node.arguments();
        let other = arguments.next();
        if arguments.next().is_some() {
            return None;
        }
        if !self.wants_predicate {
            return (name.ends_with('?') && other.is_none()).then_some((number, name));
        }
        let other = other.filter(|_| !name.ends_with('?'))?;
        let is_zero = |node: Node<'_>| matches!(node.value(), Some(Literal::Int(0)));
        if is_zero(other) && number.kind() != Kind::Gvar {
            return Some((number, name));
        }
        let inverted = match name {
            ">" => "<",
            "<" => ">",
            name => name,
        };
        (is_zero(number) && other.kind() != Kind::Gvar).then_some((other, inverted))
    }

    fn preferred(&self, node: Node<'_>, number: Node<'_>, operator: &str) -> String {
        let source = number.source();
        if self.wants_predicate {
            let predicate = PREDICATES.iter().find(|(_, known)| *known == operator);
            let predicate = predicate.map_or("", |(predicate, _)| predicate);
            let is_operation = number.kind() == Kind::Send
                && number.is_operator_method()
                && !number.is_parenthesized();
            return match is_operation {
                true => format!("({source}).{predicate}"),
                false => format!("{source}.{predicate}"),
            };
        }
        let sign = PREDICATES.iter().find(|(known, _)| *known == operator);
        let sign = sign.map_or("", |(_, sign)| sign);
        match node.parent().is_some_and(|parent| splits(parent, node)) {
            true => format!("({source} {sign} 0)"),
            false => format!("{source} {sign} 0"),
        }
    }
}

/// `comparison_requires_parentheses?`: a call that would take a part of the comparison.
fn splits(parent: Node<'_>, node: Node<'_>) -> bool {
    let is_index = || parent.is_method("[]") || parent.is_method("[]=");
    parent.kind().is_call()
        && (parent.receiver().is_some_and(|on| on.is(node))
            || parent.is_operator_method() && !is_index())
}

/// `bitwise_predicate_candidate?`: `a & b > 0`, `(a & b).zero?` and so on.
fn is_bitwise(node: Node<'_>) -> bool {
    let Some(mut on) = node.receiver() else {
        return false;
    };
    if on.kind() == Kind::Begin {
        match (on.child(0), on.child(1)) {
            (Some(inside), None) => on = inside,
            _ => return false,
        }
    }
    let is_and = on.kind() == Kind::Send
        && on.is_method("&")
        && on.receiver().is_some()
        && on.arguments().count() == 1;
    let is_zero = |node: Node<'_>| matches!(node.value(), Some(Literal::Int(0)));
    is_and
        && match node.method_name() {
            Some("positive?" | "zero?") => !node.has_arguments(),
            Some(">" | "==") => {
                node.arguments().count() == 1 && node.first_argument().is_some_and(is_zero)
            }
            _ => false,
        }
}
