//! `if !a`: RuboCop's `NegativeConditional` and `ConditionCorrector`.

use super::configurable_enforced_style::EnforcedStyle;
use crate::plugin::{ConfigError, CopConfig, Cx, Kind, Node, Part};

/// The forms of `if` or `unless` that a cop is about.
#[derive(Clone, Copy, PartialEq)]
pub enum Form {
    Both,
    Prefix,
    Postfix,
}

impl Form {
    /// # Errors
    /// On another style, or none.
    pub fn enforced(config: &CopConfig) -> Result<Self, ConfigError> {
        let styles = [
            ("both", Form::Both),
            ("prefix", Form::Prefix),
            ("postfix", Form::Postfix),
        ];
        Ok(EnforcedStyle::new(config, &styles)?.chosen())
    }

    pub fn has(self, node: Node<'_>) -> bool {
        match self {
            Form::Both => true,
            Form::Prefix => !node.is_modifier_form(),
            Form::Postfix => node.is_modifier_form(),
        }
    }
}

/// `check_negative_conditional`
pub fn check<'a>(node: Node<'a>, cx: &mut Cx<'a>) {
    let (Some(keyword), Some(condition)) = (node.loc(Part::Keyword), node.condition()) else {
        return;
    };
    let Some(condition) = last_part(condition) else {
        if node
            .condition()
            .is_some_and(|it| it.first_child().is_some())
        {
            cx.hand_over("RuboCop fails on a condition that ends in `()`");
        }
        return;
    };
    let Some(negated) = negated(condition) else {
        return;
    };
    let is_double = self::negated(negated).is_some();
    if is_double || node.kind() == Kind::If && node.has_else() {
        return;
    }
    let current = cx.text(keyword);
    let inverse = match current {
        "if" => "unless",
        "unless" => "if",
        "while" => "until",
        _ => "while",
    };
    let message = format!("Favor `{inverse}` over `{current}` for negative conditions.");
    cx.offense_with_fix(node, message, |fixer, _| {
        fixer.replace(keyword, inverse);
        fixer.replace(condition, negated.source());
    });
}

/// What decides in `(a; (b))`.
fn last_part(mut condition: Node<'_>) -> Option<Node<'_>> {
    while condition.kind() == Kind::Begin {
        condition = condition.children().last()?;
    }
    Some(condition)
}

/// `a` in `!a`.
fn negated(node: Node<'_>) -> Option<Node<'_>> {
    let is_negation = node.kind() == Kind::Send && node.is_method("!") && !node.has_arguments();
    node.receiver().filter(|_| is_negation)
}
