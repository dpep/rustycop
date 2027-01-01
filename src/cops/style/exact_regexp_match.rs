//! Adapted from RuboCop's `style/exact_regexp_match.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::regexp_tree::{Part, Regexp};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/ExactRegexpMatch", |_config| Ok(ExactRegexpMatch))
}

struct ExactRegexpMatch;

impl Cop for ExactRegexpMatch {
    fn interests(&self) -> Interests {
        Interests::new().calls(&["=~", "===", "!~", "match", "match?"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let (Some(receiver), Some(argument)) = (node.receiver(), node.first_argument()) else {
            return;
        };
        // `String#===` is `==`.
        let (regexp, subject) = match node.method_name() {
            Some("===") if node.kind() == Kind::Send => (receiver, argument),
            Some("===") => return,
            _ => (argument, receiver),
        };
        if regexp.kind() != Kind::Regexp || argument.right_sibling().is_some() {
            return;
        }
        let Some(text) = exact_text(regexp, cx) else {
            return;
        };
        let operator = if node.is_method("!~") { "!=" } else { "==" };
        let text = text.replace('\\', "\\\\").replace('\'', "\\'");
        let prefer = format!("{} {operator} '{text}'", subject.source());
        cx.offense_with_fix(node, format!("Use `{prefer}`."), |fixer, _| {
            if is_boolean(node) || is_condition(node) {
                let code = match needs_parentheses(node) {
                    true => format!("({prefer})"),
                    false => prefer,
                };
                fixer.replace(node, code);
            }
        });
    }
}

/// `b` for `/\Ab\z/`.
fn exact_text(regexp: Node<'_>, cx: &mut Cx<'_>) -> Option<String> {
    let mut parts = regexp.children();
    let (Some(code), Some(options), None) = (parts.next(), parts.next(), parts.next()) else {
        return None;
    };
    let code = code.str_value()?;
    if !code.starts_with("\\A") || !code.contains("\\z") || options.slots().next().is_some() {
        return None;
    }
    let regexp = Regexp::of_string(code, 0, cx)?;
    let [start, literal, end, ..] = regexp.tree.as_ref()?.children.as_slice() else {
        return None;
    };
    let is_exact = regexp.text(start) == "\\A"
        && literal.part == Part::Literal
        && literal.quantifier.is_none()
        && regexp.text(end) == "\\z";
    is_exact.then(|| regexp.text(literal).to_owned())
}

fn is_boolean(node: Node<'_>) -> bool {
    node.kind() == Kind::Send && matches!(node.method_name(), Some("===" | "!~" | "match?"))
}

/// `truthiness_only?`: whether nothing looks at the index or `MatchData` that it returns.
fn is_condition(node: Node<'_>) -> bool {
    use Kind::*;
    let Some(parent) = node.parent().filter(|_| node.is_value_used()) else {
        return true;
    };
    match parent.kind() {
        Begin | And | Or => is_condition(parent),
        If | While | Until => parent
            .condition()
            .is_some_and(|condition| condition.is(node)),
        kind => kind == Send && parent.is_method("!"),
    }
}

fn needs_parentheses(node: Node<'_>) -> bool {
    node.parent()
        .filter(|parent| parent.kind().is_call())
        .is_some_and(|call| {
            call.receiver().is_some_and(|on| on.is(node))
                || call.is_operator_method() && !call.is_method("[]")
        })
}
