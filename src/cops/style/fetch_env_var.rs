//! Adapted from RuboCop's `style/fetch_env_var.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Value};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/FetchEnvVar", |config| {
        Ok(FetchEnvVar {
            defaults_to_nil: config.get("DefaultToNil").is_none_or(Value::is_truthy),
            allowed: config.names("AllowedVariables"),
        })
    })
}

struct FetchEnvVar {
    defaults_to_nil: bool,
    allowed: Vec<String>,
}

impl Cop for FetchEnvVar {
    fn interests(&self) -> Interests {
        Interests::new().consts(&["ENV"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if !node.is_global_const("ENV") {
            return;
        }
        let is_lookup = |it: &Node<'_>| {
            it.kind() == Kind::Send
                && it.is_method("[]")
                && it.receiver().is_some_and(|receiver| receiver.is(node))
                && it.arguments().count() == 1
        };
        let Some(lookup) = node.parent().filter(is_lookup) else {
            return;
        };
        let Some(key) = lookup.first_argument() else {
            return;
        };
        if self.is_allowed(key) || may_be_nil(lookup) {
            return;
        }
        let key = key.source();
        let default = if self.defaults_to_nil { ", nil" } else { "" };
        let message = format!("Use `ENV.fetch({key}{default})` instead of `ENV[{key}]`.");
        cx.offense_with_fix(lookup, message, |fixer, _| {
            fixer.replace(lookup, format!("{}.fetch({key}{default})", node.source()));
        });
    }
}

impl FetchEnvVar {
    fn is_allowed(&self, key: Node<'_>) -> bool {
        let value = key.str_value().filter(|_| key.kind() == Kind::Str);
        value.is_some_and(|value| self.allowed.iter().any(|name| name == value))
    }
}

/// `allowable_use?`: as a flag, before a `.` or `||`, or where it is assigned.
fn may_be_nil(node: Node<'_>) -> bool {
    if is_in_condition(node) {
        return true;
    }
    let Some(parent) = node.parent() else {
        return false;
    };
    let is = |it: Option<Node<'_>>| it.is_some_and(|it| it.same_code(node));
    match parent.kind() {
        Kind::Send | Kind::Csend => {
            let is_compared = parent.is_prefix_bang() || parent.is_comparison_method();
            let is_called =
                parent.is_dot() || parent.is_safe_navigation() || parent.is_setter_method();
            parent.kind() == Kind::Send && is_compared || is_called && is(parent.receiver())
        }
        Kind::Or => is(parent.lhs()) || parent.parent().is_some_and(|it| it.kind() == Kind::Or),
        Kind::Casgn => is(parent.namespace()),
        kind => Kind::SHORTHAND_ASGN.contains(&kind) && is(parent.lhs()),
    }
}

/// `used_if_condition_in_body?`: the nearest `if` asks for it.
fn is_in_condition(node: Node<'_>) -> bool {
    let condition = node.ancestors().find(|it| it.kind() == Kind::If);
    let Some(condition) = condition.and_then(Node::condition) else {
        return false;
    };
    let has = |part: Node<'_>| condition.children().any(|it| it.same_code(part));
    if condition.kind() == Kind::Send {
        let is_same = condition.children().count() == node.children().count()
            && std::iter::zip(condition.children(), node.children()).all(|(a, b)| a.same_code(b));
        if is_same || condition.is_assignment_method() && node.children().all(has) {
            return true;
        }
        if !condition.is_comparison_method() && !condition.is_predicate_method() {
            return false;
        }
    }
    has(node)
}
